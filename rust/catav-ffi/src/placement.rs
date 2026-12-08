//! Where the cat's window goes, with no cat (the contract's "Placement"): `Placement` and
//! `FullScreen` as the window controller asks them, one request at a time.
//!
//! A request is `{"op":…, …the function's arguments}`; the reply is `{"result":…}`. Geometry
//! crosses in CoreGraphics' `Codable` forms, as the shell's `JSONEncoder` writes them: a rect is
//! `[[x,y],[width,height]]`, a size `[width,height]`, an anchor `CornerAnchor`'s
//! `{"displayID","corner","offset":[dx,dy]}` (the form stored in `catav.anchor`), and the displays'
//! visible frames `{"<display id>":rect}`. Every number is within ±1e9
//! (`catav_shell::bounds::bounded`), so the arithmetic stays finite.

use crate::{owned_c_string, utf8};
use catav_core::geom::{Rect, Size};
use catav_core::placement::{CornerAnchor, FullScreen, Placement};
use catav_shell::bounds::bounded;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::ffi::c_char;
use std::ptr;

/// A `CGRect`'s `Codable` form: `[[x, y], [width, height]]`.
type RectJson = [[f64; 2]; 2];

/// A `CGSize`'s: `[width, height]`.
type SizeJson = [f64; 2];

/// The displays' visible frames by display id, in decimal.
type FramesJson = BTreeMap<String, RectJson>;

/// A request: the op and the Rust function's arguments by name, in camelCase (`ID` as the Mac app
/// writes it).
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
enum Request {
    Anchor {
        frame: RectJson,
        visible: RectJson,
        #[serde(rename = "displayID")]
        display_id: u32,
    },
    Frame {
        anchor: CornerAnchor,
        size: SizeJson,
        #[serde(rename = "visibleFrames")]
        visible_frames: FramesJson,
        #[serde(rename = "mainID")]
        main_id: u32,
    },
    Clamp {
        rect: RectJson,
        bounds: RectJson,
    },
    TargetFrame {
        #[serde(default)]
        anchor: Option<CornerAnchor>,
        size: SizeJson,
        #[serde(rename = "visibleFrames")]
        visible_frames: FramesJson,
        #[serde(default, rename = "mainID")]
        main_id: Option<u32>,
        #[serde(default, rename = "preferredID")]
        preferred_id: Option<u32>,
    },
    DefaultFrame {
        size: SizeJson,
        #[serde(rename = "mainVisible")]
        main_visible: RectJson,
    },
    IsFullScreen {
        #[serde(rename = "appWindowBounds")]
        app_window_bounds: Vec<RectJson>,
        #[serde(rename = "screenFrame")]
        screen_frame: RectJson,
    },
}

fn rect([[x, y], [width, height]]: RectJson) -> Option<Rect> {
    for n in [x, y, width, height] {
        bounded(n)?;
    }
    Some(Rect::new(x, y, width, height))
}

fn size([width, height]: SizeJson) -> Option<Size> {
    Some(Size::new(bounded(width)?, bounded(height)?))
}

fn anchor(a: CornerAnchor) -> Option<CornerAnchor> {
    bounded(a.offset.dx)?;
    bounded(a.offset.dy)?;
    Some(a)
}

fn frames(json: FramesJson) -> Option<BTreeMap<u32, Rect>> {
    json.into_iter()
        .map(|(id, r)| Some((id.parse().ok()?, rect(r)?)))
        .collect()
}

fn rect_value(r: Rect) -> Value {
    json!([[r.origin.x, r.origin.y], [r.size.width, r.size.height]])
}

/// The function's result, or `None` if an argument is out of range.
fn answer(request: Request) -> Option<Value> {
    Some(match request {
        Request::Anchor {
            frame,
            visible,
            display_id,
        } => serde_json::to_value(Placement::anchor(
            &rect(frame)?,
            &rect(visible)?,
            display_id,
        ))
        .ok()?,
        Request::Frame {
            anchor: a,
            size: s,
            visible_frames,
            main_id,
        } => rect_value(Placement::frame(
            &anchor(a)?,
            size(s)?,
            &frames(visible_frames)?,
            main_id,
        )),
        Request::Clamp { rect: r, bounds } => {
            rect_value(Placement::clamp(&rect(r)?, &rect(bounds)?))
        }
        Request::TargetFrame {
            anchor: a,
            size: s,
            visible_frames,
            main_id,
            preferred_id,
        } => {
            let a = match a {
                Some(a) => Some(anchor(a)?),
                None => None,
            };
            let frames = frames(visible_frames)?;
            Placement::target_frame(a.as_ref(), size(s)?, &frames, main_id, preferred_id)
                .map_or(Value::Null, rect_value)
        }
        Request::DefaultFrame {
            size: s,
            main_visible,
        } => rect_value(Placement::default_frame(size(s)?, &rect(main_visible)?)),
        Request::IsFullScreen {
            app_window_bounds,
            screen_frame,
        } => {
            let bounds: Vec<Rect> = app_window_bounds
                .into_iter()
                .map(rect)
                .collect::<Option<_>>()?;
            Value::Bool(FullScreen::is_full_screen(&bounds, &rect(screen_frame)?))
        }
    })
}

/// A placement question, answered as `{"result":…}` (the module's doc has the forms):
/// - `{"op":"anchor","frame","visible","displayID"}` → `CornerAnchor`;
/// - `{"op":"frame","anchor","size","visibleFrames","mainID"}` → rect;
/// - `{"op":"clamp","rect","bounds"}` → rect;
/// - `{"op":"targetFrame","anchor"?,"size","visibleFrames","mainID"?,"preferredID"?}` → rect, or
///   null when no display is attached;
/// - `{"op":"defaultFrame","size","mainVisible"}` → rect;
/// - `{"op":"isFullScreen","appWindowBounds":[rect…],"screenFrame"}` → bool.
///
/// NULL for malformed JSON, an unknown op, a missing or mistyped argument, or a number beyond
/// ±1e9. The caller frees the reply.
///
/// # Safety
///
/// `request_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_placement(request_json: *const c_char) -> *mut c_char {
    // SAFETY: the caller's contract.
    let Some(result) = unsafe { utf8(request_json) }
        .and_then(|j| serde_json::from_str::<Request>(j).ok())
        .and_then(answer)
    else {
        return ptr::null_mut();
    };
    owned_c_string(&json!({ "result": result }).to_string())
}
