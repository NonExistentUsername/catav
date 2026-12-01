# CatArt

The illustrated cat ships from this folder. It is produced by the importer, never edited by hand:

    make catart
    build/DerivedData/Build/Products/Debug/catart import <illustrator.svg> --out Catav/Resources/CatArt

(`import` replaces this folder with `manifest.json` + `parts/*.svg`.) While the folder has no
`manifest.json`, the app draws the built-in code-drawn cat. Placeholder art (`make art-placeholder`)
is for development only and must never be copied here for a release.
