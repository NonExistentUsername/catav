/// Fallback keycap labels (US layout), used until the app supplies labels from the active input source.
public enum USKeyLabels {
    public static let labels: [KeyCode: String] = {
        let pairs: [(KeyCode, String)] = [
            (.a, "A"), (.s, "S"), (.d, "D"), (.f, "F"), (.h, "H"), (.g, "G"), (.z, "Z"), (.x, "X"), (.c, "C"),
            (.v, "V"), (.b, "B"), (.q, "Q"), (.w, "W"), (.e, "E"), (.r, "R"), (.y, "Y"), (.t, "T"), (.one, "1"),
            (.two, "2"), (.three, "3"), (.four, "4"), (.six, "6"), (.five, "5"), (.equal, "="), (.nine, "9"),
            (.seven, "7"), (.minus, "-"), (.eight, "8"), (.zero, "0"), (.rightBracket, "]"), (.o, "O"), (.u, "U"),
            (.leftBracket, "["), (.i, "I"), (.p, "P"), (.l, "L"), (.j, "J"), (.quote, "'"), (.k, "K"),
            (.semicolon, ";"), (.backslash, "\\"), (.comma, ","), (.slash, "/"), (.n, "N"), (.m, "M"),
            (.period, "."), (.grave, "`"), (.isoSection, "§"), (.jisYen, "¥"), (.jisUnderscore, "_"),
        ]
        return Dictionary(uniqueKeysWithValues: pairs)
    }()
}
