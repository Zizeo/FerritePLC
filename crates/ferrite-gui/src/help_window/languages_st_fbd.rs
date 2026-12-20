//! Categories 4 & 5: Structured Text (ST) and Function Block Diagram (FBD) help topics.

use iced::Element;
use iced::widget::column;

use super::widgets::{
    Availability, callout_box, code_snippet, paragraph, section_title, symbol_card, table_card,
    topic_header,
};
use crate::i18n::UiLanguage;
use crate::theme::StudioTheme;

// ---------------------------------------------------------------------------
// Verified ST Snippets (parsed in help_window::tests)
// ---------------------------------------------------------------------------

pub(super) const ST_EXAMPLE_LITERALS: &str = "PROGRAM Demo_Literals
VAR
    bFlag : BOOL := TRUE;
    nCount : DINT := 142;
    fPressure : REAL := 101.325;
    tDelay : TIME := T#5250ms;
    sMessage : STRING := 'FerritePLC Ready';
    xOut : BOOL := FALSE;
END_VAR
(* Block comment: single-line // comments also work *)
// Drive a physical output and read an input bit
IF %IX0.0 AND bFlag THEN
    %MW10 := nCount + 1;
    xOut := TRUE;
END_IF;
END_PROGRAM";

pub(super) const ST_EXAMPLE_LITERALS_FR: &str = "PROGRAM Demo_Literals
VAR
    bFlag : BOOL := TRUE;
    nCount : DINT := 142;
    fPressure : REAL := 101.325;
    tDelay : TIME := T#5250ms;
    sMessage : STRING := 'FerritePLC Ready';
    xOut : BOOL := FALSE;
END_VAR
(* Commentaire bloc : les commentaires // sur une ligne fonctionnent aussi *)
// Piloter une sortie physique et lire un bit d'entrée
IF %IX0.0 AND bFlag THEN
    %MW10 := nCount + 1;
    xOut := TRUE;
END_IF;
END_PROGRAM";

pub(super) const ST_EXAMPLE_FB_CALL: &str = "// Invoke a registered Function Block instance with named pins
Mix_Timer(IN := Start_Permissive, PT := T#5s, Q => Mix_Done, ET => Mix_Elapsed);";

pub(super) const ST_EXAMPLE_FB_CALL_FR: &str = "// Appeler une instance de Bloc Fonctionnel enregistrée avec broches nommées
Mix_Timer(IN := Start_Permissive, PT := T#5s, Q => Mix_Done, ET => Mix_Elapsed);";

pub(super) const ST_EXAMPLE_IF_CASE: &str = "IF Tank_Level > 95.0 THEN
    Inlet_Valve := FALSE;
    High_Alarm := TRUE;
ELSIF Tank_Level < 20.0 THEN
    Inlet_Valve := TRUE;
    Low_Alarm := TRUE;
ELSE
    High_Alarm := FALSE;
    Low_Alarm := FALSE;
END_IF;

CASE Operating_Mode OF
    1: System_State := 'Manual Jog';
    2: System_State := 'Semi-Automatic';
    3, 4, 5: System_State := 'Automated Batch';
ELSE
    System_State := 'Standby / E-Stop';
END_CASE;";

pub(super) const ST_EXAMPLE_LOOPS: &str = "PROGRAM Loop_Demo
VAR
    i : DINT := 0;
    Total : DINT := 0;
    Timeout_Counter : DINT := 0;
END_VAR
(* Bounded FOR loop *)
FOR i := 0 TO 9 BY 1 DO
    Total := Total + i;
    IF Total > 20 THEN
        EXIT;
    END_IF;
END_FOR;

(* WHILE loop with CONTINUE *)
WHILE Sensor_Busy AND Timeout_Counter < 100 DO
    Timeout_Counter := Timeout_Counter + 1;
    IF Skip_Sample THEN
        CONTINUE;
    END_IF;
END_WHILE;

(* Post-test REPEAT ... UNTIL loop *)
REPEAT
    Timeout_Counter := Timeout_Counter - 1;
UNTIL Timeout_Counter <= 0
END_REPEAT;
END_PROGRAM";

pub(super) const ST_EXAMPLE_LOOPS_FR: &str = "PROGRAM Loop_Demo
VAR
    i : DINT := 0;
    Total : DINT := 0;
    Timeout_Counter : DINT := 0;
END_VAR
(* Boucle FOR bornée *)
FOR i := 0 TO 9 BY 1 DO
    Total := Total + i;
    IF Total > 20 THEN
        EXIT;
    END_IF;
END_FOR;

(* Boucle WHILE avec CONTINUE *)
WHILE Sensor_Busy AND Timeout_Counter < 100 DO
    Timeout_Counter := Timeout_Counter + 1;
    IF Skip_Sample THEN
        CONTINUE;
    END_IF;
END_WHILE;

(* Boucle REPEAT ... UNTIL à test en fin *)
REPEAT
    Timeout_Counter := Timeout_Counter - 1;
UNTIL Timeout_Counter <= 0
END_REPEAT;
END_PROGRAM";

pub(super) const ST_FUNC_EXAMPLE: &str = "FUNCTION Clamp_Scale : REAL
VAR_INPUT
    Raw_mA : REAL;
END_VAR
VAR_TEMP
    Clamped : REAL;
END_VAR
Clamped := LIMIT(4.0, Raw_mA, 20.0);
Clamp_Scale := ((Clamped - 4.0) / 16.0) * 100.0;
END_FUNCTION";

pub(super) const ST_EXAMPLE_MATH: &str = "(* Scaling analog 4-20mA sensor to 0-100% and computing power *)
Raw_Clamped := LIMIT(4.0, Raw_Input_mA, 20.0);
Percentage := ((Raw_Clamped - 4.0) / 16.0) * 100.0;
Power_Sq := EXPT(Voltage, 2.0) / Resistance;";

pub(super) const ST_EXAMPLE_MATH_FR: &str = "(* Mise à l'échelle d'un capteur 4-20 mA vers 0-100 % et calcul de puissance *)
Raw_Clamped := LIMIT(4.0, Raw_Input_mA, 20.0);
Percentage := ((Raw_Clamped - 4.0) / 16.0) * 100.0;
Power_Sq := EXPT(Voltage, 2.0) / Resistance;";

pub(super) const ST_EXAMPLE_STRING_BIT: &str = "PROGRAM String_Bit_Demo
VAR
    Word_Mask : DINT := 15;
    Shifted : DINT := 0;
    Batch_Code : STRING := 'LOT-42';
    Prefix : STRING := '';
    Banner : STRING := '';
    Level_Int : INT := 75;
    Level_Txt : STRING := '';
END_VAR
Shifted := SHL(Word_Mask, 2);
Prefix := LEFT(Batch_Code, 3);
Level_Txt := REAL_TO_STRING(INT_TO_REAL(Level_Int));
Banner := CONCAT(Prefix, ': ', Level_Txt);
END_PROGRAM";

#[cfg(test)]
pub(super) const ALL_ST_PROGRAM_SNIPPETS: &[(&str, &str)] = &[
    ("ST_EXAMPLE_LITERALS", ST_EXAMPLE_LITERALS),
    ("ST_EXAMPLE_LITERALS_FR", ST_EXAMPLE_LITERALS_FR),
    ("ST_EXAMPLE_FB_CALL", ST_EXAMPLE_FB_CALL),
    ("ST_EXAMPLE_FB_CALL_FR", ST_EXAMPLE_FB_CALL_FR),
    ("ST_EXAMPLE_IF_CASE", ST_EXAMPLE_IF_CASE),
    ("ST_EXAMPLE_LOOPS", ST_EXAMPLE_LOOPS),
    ("ST_EXAMPLE_LOOPS_FR", ST_EXAMPLE_LOOPS_FR),
    ("ST_EXAMPLE_MATH", ST_EXAMPLE_MATH),
    ("ST_EXAMPLE_MATH_FR", ST_EXAMPLE_MATH_FR),
    ("ST_EXAMPLE_STRING_BIT", ST_EXAMPLE_STRING_BIT),
];

#[cfg(test)]
pub(super) const ALL_ST_FUNCTION_SNIPPETS: &[(&str, &str)] =
    &[("ST_FUNC_EXAMPLE", ST_FUNC_EXAMPLE)];

// ---------------------------------------------------------------------------
// 4. Structured Text (ST)
// ---------------------------------------------------------------------------

pub(super) fn render_st_syntax<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Structured Text (ST) Syntax, Units & Operators",
                "Syntaxe, Unités & Opérateurs Structured Text (ST)"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Structured Text is a case-insensitive imperative IEC 61131-3 language. An `.st` POU can be a bare statement list, a `PROGRAM ... END_PROGRAM` block with local `VAR`/`VAR_INPUT`/`VAR_OUTPUT`/`VAR_TEMP`, or a pure `FUNCTION <name> : <Type> ... END_FUNCTION`.",
            "Le Texte Structuré est un langage impératif CEI 61131-3 insensible à la casse. Une POU `.st` peut contenir une liste d'instructions directe, un bloc `PROGRAM ... END_PROGRAM` avec `VAR`/`VAR_INPUT`/`VAR_OUTPUT`/`VAR_TEMP`, ou une `FUNCTION ... END_FUNCTION`."
        )),
        section_title(lang.tr("Operators & Precedence", "Opérateurs & Précédence")),
        table_card(
            &[
                lang.tr("Category", "Catégorie"),
                lang.tr("Operators", "Opérateurs"),
                lang.tr("Notes & Semantics", "Notes & Sémantique"),
            ],
            &[
                &[
                    lang.tr("Assignment", "Affectation"),
                    ":=",
                    lang.tr(
                        "Assigns an expression result to a tag, local var, or direct address.",
                        "Affecte le résultat d'une expression à une variable ou adresse directe.",
                    ),
                ],
                &[
                    lang.tr("Arithmetic", "Arithmétique"),
                    "+, -, *, /, MOD, unary -",
                    lang.tr(
                        "Addition, subtraction, multiplication, division, modulo, negation. For exponentiation use EXPT(a, b) (`**` is not supported).",
                        "Addition, soustraction, multiplication, division, modulo, opposé. Pour la puissance, utilisez EXPT(a, b) (`**` non supporté).",
                    ),
                ],
                &[
                    lang.tr("Comparison", "Comparaison"),
                    "=, <>, <, <=, >, >=",
                    lang.tr(
                        "Equal, Not Equal, Less, Less/Equal, Greater, Greater/Equal (float equality uses tight epsilon).",
                        "Égal, Différent, Inférieur, Inférieur/Égal, Supérieur, Supérieur/Égal.",
                    ),
                ],
                &[
                    lang.tr("Logical / Bitwise", "Logique / Binaire"),
                    "OR, XOR, AND, NOT",
                    lang.tr(
                        "Boolean logic on BOOL; bitwise OR/XOR/AND on integer types; NOT on BOOL, INT, and DINT.",
                        "Logique booléenne sur BOOL ; opérations bit-à-bit sur entiers ; NOT sur BOOL, INT et DINT.",
                    ),
                ],
            ],
        ),
        section_title(lang.tr("Programs, Literals, Direct I/O & FB Calls", "Programmes, Littéraux & Appels FB")),
        code_snippet(lang.tr(ST_EXAMPLE_LITERALS, ST_EXAMPLE_LITERALS_FR)),
        code_snippet(lang.tr(ST_EXAMPLE_FB_CALL, ST_EXAMPLE_FB_CALL_FR)),
        callout_box(
            lang.tr("ST Lexer & Studio Editor Notes", "Particularités du Lexer ST & Éditeur Studio"),
            lang.tr(
                "ST literals support decimal integers/reals, single-unit TIME (`T#5s`, `T#5250ms`), single-quoted `'strings'`, and `%I/%Q/%M` (`X/B/W/D`). Compound durations (`T#1h30m`), base-prefixed numbers (`16#FF`, `2#1010`), `%ML` 64-bit direct addresses, and array indexing (`Arr[i]`) are not yet supported in the ST lexer (though base/compound literals work in LD, FBD, and tag initializers). The Studio ST editor provides syntax highlighting, live `Syntax OK` / error counts, cursor `Ln/Col`, clickable line-number gutter (`>` active, `!` error), and live referenced tag readouts.",
                "Le lexer ST accepte entiers/réels décimaux, durées simples (`T#5s`, `T#5250ms`), chaînes `'...'` et `%I/%Q/%M` (`X/B/W/D`). Les durées composées (`T#1h30m`), littéraux `16#FF`/`2#1010`, `%ML` et tableaux `Arr[i]` ne sont pas encore dans le lexer ST. L'éditeur Studio offre coloration syntaxique, validation temps réel, numéro de ligne cliquable (`>` actif, `!` erreur) et valeurs live."
            ),
            StudioTheme::ACCENT_CYAN,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_st_control_flow<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Control Flow (IF, CASE, FOR, WHILE, REPEAT, FUNCTION)",
                "Structures de Contrôle (IF, CASE, FOR, WHILE, REPEAT, FUNCTION)"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Structured Text supports IF/ELSIF/ELSE, integer CASE selection, FOR/WHILE/REPEAT loops, EXIT/CONTINUE/RETURN jumps, and reusable user FUNCTION blocks.",
            "Le Texte Structuré supporte IF/ELSIF/ELSE, CASE sur entiers, les boucles FOR/WHILE/REPEAT, les sauts EXIT/CONTINUE/RETURN et les fonctions utilisateur FUNCTION."
        )),
        section_title("IF ... ELSIF ... ELSE & CASE ... OF"),
        code_snippet(ST_EXAMPLE_IF_CASE),
        section_title("FOR, WHILE, REPEAT ... UNTIL, EXIT & CONTINUE"),
        code_snippet(lang.tr(ST_EXAMPLE_LOOPS, ST_EXAMPLE_LOOPS_FR)),
        section_title("FUNCTION ... END_FUNCTION & RETURN"),
        code_snippet(ST_FUNC_EXAMPLE),
        callout_box(
            lang.tr("CASE Labels & Loop Safety Guard", "Étiquettes CASE & Garde-Fou de Boucle"),
            lang.tr(
                "CASE labels support comma-separated integer literals (`3, 4, 5:`); range syntax (`3..5:`) is not supported. All loops (FOR, WHILE, REPEAT) enforce a deterministic safety limit of 10,000 iterations per scan (DEFAULT_MAX_LOOP_ITERATIONS), and user functions enforce MAX_CALL_DEPTH = 64.",
                "Les étiquettes CASE acceptent des entiers séparés par des virgules (`3, 4, 5:`) mais pas les plages `3..5:`. Toutes les boucles sont bornées à 10 000 itérations par cycle pour préserver le déterminisme (MAX_CALL_DEPTH = 64 pour les fonctions)."
            ),
            StudioTheme::ACCENT_AMBER,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_st_math<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Standard Math & Selection Functions",
                "Fonctions Mathématiques & de Sélection"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "FerriteIR provides 16 mathematical functions and 5 selection functions callable from Structured Text and SFC receptivities (using positional arguments).",
            "FerriteIR fournit 16 fonctions mathématiques et 5 fonctions de sélection utilisables en Texte Structuré et dans les réceptivités SFC (par arguments positionnels)."
        )),
        section_title(lang.tr("16 Mathematical Functions", "16 Fonctions Mathématiques")),
        table_card(
            &[
                lang.tr("Function", "Fonction"),
                lang.tr("Arity / Types", "Arité / Types"),
                lang.tr("Description", "Description"),
            ],
            &[
                &["ABS(x)", "1 arg (Numeric)", lang.tr("Absolute value |x|", "Valeur absolue |x|")],
                &["SQRT(x)", "1 arg -> REAL", lang.tr("Square root of non-negative x", "Racine carrée de x >= 0")],
                &["LN(x) / LOG(x)", "1 arg -> REAL", lang.tr("Natural log (base e) / Common log (base 10)", "Logarithme népérien (base e) / décimal (base 10)")],
                &["EXP(x)", "1 arg -> REAL", lang.tr("Exponential e^x", "Exponentielle e^x")],
                &["EXPT(base, exp)", "2 args -> REAL", lang.tr("Power base^exp (replaces `**`)", "Puissance base^exp (remplace `**`)")],
                &["SIN / COS / TAN", "1 arg (rad) -> REAL", lang.tr("Trigonometric functions in radians", "Fonctions trigonométriques en radians")],
                &["ASIN / ACOS / ATAN", "1 arg -> REAL", lang.tr("Inverse trigonometric functions (ATAN2 not included)", "Fonctions trigonométriques inverses (sans ATAN2)")],
                &["TRUNC / ROUND / CEIL / FLOOR", "1 arg -> REAL", lang.tr("Truncation, nearest rounding, ceiling, and floor", "Troncature, arrondi, plafond et plancher")],
            ],
        ),
        section_title(lang.tr("5 Selection Functions", "5 Fonctions de Sélection")),
        table_card(
            &[
                lang.tr("Function", "Fonction"),
                lang.tr("Signature", "Signature"),
                lang.tr("Description", "Description"),
            ],
            &[
                &["MIN(a, b, ...)", "2..N args", lang.tr("Minimum across 2 or more values", "Minimum parmi 2 valeurs ou plus")],
                &["MAX(a, b, ...)", "2..N args", lang.tr("Maximum across 2 or more values", "Maximum parmi 2 valeurs ou plus")],
                &["LIMIT(min, val, max)", "3 args -> REAL", lang.tr("Clamps val between min and max bounds", "Écrête val entre les bornes min et max")],
                &["SEL(G, IN0, IN1)", "3 args", lang.tr("Binary selector: returns IN0 if G is FALSE, IN1 if G is TRUE", "Sélecteur binaire : renvoie IN0 si G=FAUX, IN1 si G=VRAI")],
                &["MUX(K, IN0, IN1, ...)", "2..N args", lang.tr("Multiplexer: selects 0-based input K from IN0..", "Multiplexeur : sélectionne l'entrée d'indice K (base 0)")],
            ],
        ),
        code_snippet(lang.tr(ST_EXAMPLE_MATH, ST_EXAMPLE_MATH_FR)),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_st_string_bit_convert<'a, Message: 'a>(
    lang: UiLanguage,
) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Bit-Shift, String & Type Conversion Functions",
                "Fonctions Binaire, Chaînes & Conversions de Types"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "In addition to math/selection, FerriteIR includes 4 bit-shift/rotate functions, 9 IEC string functions, and 82 explicit `*_TO_*` type conversions (116 standard functions total).",
            "En plus des fonctions math/sélection, FerriteIR intègre 4 fonctions de décalage/rotation binaire, 9 fonctions sur chaînes et 82 conversions `*_TO_*` (116 fonctions standards au total)."
        )),
        section_title(lang.tr("Bitwise Shift & Rotate (4)", "Décalages & Rotations Binaires (4)")),
        table_card(
            &[
                lang.tr("Function", "Fonction"),
                lang.tr("Arguments", "Arguments"),
                lang.tr("Behavior", "Comportement"),
            ],
            &[
                &["SHL(IN, N) / SHR(IN, N)", "Int/Dint, N bits", lang.tr("Logical shift left / right (16-bit for INT, 32-bit for DINT)", "Décalage logique gauche / droite (16 bits pour INT, 32 bits pour DINT)")],
                &["ROL(IN, N) / ROR(IN, N)", "Int/Dint, N bits", lang.tr("Bitwise rotate left / right within 16-bit or 32-bit width", "Rotation binaire gauche / droite sur 16 ou 32 bits")],
            ],
        ),
        section_title(lang.tr("String Manipulation (9)", "Manipulation de Chaînes (9)")),
        table_card(
            &[
                lang.tr("Function", "Fonction"),
                lang.tr("Signature", "Signature"),
                lang.tr("Behavior", "Comportement"),
            ],
            &[
                &["LEN(S)", "STRING -> INT", lang.tr("Character length of string S", "Longueur en caractères de la chaîne S")],
                &["CONCAT(S1, S2, ...)", "2..N STRINGs -> STRING", lang.tr("Concatenates 2 or more strings", "Concatène 2 chaînes ou plus")],
                &["LEFT(S, L) / RIGHT(S, L)", "STRING, INT -> STRING", lang.tr("Extracts first L or last L characters", "Extrait les L premiers ou L derniers caractères")],
                &["MID(S, L, P)", "STRING, INT, INT -> STRING", lang.tr("Extracts L characters starting at 1-based position P", "Extrait L caractères à partir de la position 1-indexée P")],
                &["INSERT(S1, S2, P)", "STRING, STRING, INT -> STRING", lang.tr("Inserts S2 into S1 after position P", "Insère S2 dans S1 après la position P")],
                &["DELETE(S, L, P)", "STRING, INT, INT -> STRING", lang.tr("Deletes L characters starting at 1-based position P", "Supprime L caractères à partir de la position P")],
                &["REPLACE(S1, S2, L, P)", "STRING, STRING, INT, INT -> STRING", lang.tr("Replaces L characters in S1 at P with S2", "Remplace L caractères de S1 à la position P par S2")],
                &["FIND(S1, S2)", "STRING, STRING -> INT", lang.tr("1-based index of S2 in S1 (0 if not found)", "Position 1-indexée de S2 dans S1 (0 si absent)")],
            ],
        ),
        section_title(lang.tr("Explicit Type Conversions (82 *_TO_*)", "Conversions Explicites (82 *_TO_*)")),
        table_card(
            &[
                lang.tr("Conversion Family", "Famille de Conversion"),
                lang.tr("Supported Pairs", "Paires Supportées"),
            ],
            &[
                &[lang.tr("Core Numeric / Bool / Time", "Numérique / Bool / Temps"), "INT_TO_REAL, DINT_TO_REAL, BOOL_TO_REAL, TIME_TO_REAL, REAL_TO_INT, DINT_TO_INT, BOOL_TO_INT, REAL_TO_DINT, INT_TO_DINT, BOOL_TO_DINT, TIME_TO_DINT, INT_TO_BOOL, DINT_TO_BOOL, REAL_TO_BOOL"],
                &[lang.tr("64-bit Float (LREAL)", "Flottant 64 bits (LREAL)"), lang.tr("{REAL, INT, DINT, LINT, BOOL, TIME} <-> LREAL (12 pairs)", "{REAL, INT, DINT, LINT, BOOL, TIME} <-> LREAL (12 paires)")],
                &[lang.tr("Signed / Unsigned Widths", "Entiers Signés / Non-Signés"), "SINT <-> {INT, DINT, LINT, REAL}; USINT <-> INT; UINT <-> {INT, DINT}; UDINT <-> DINT; ULINT <-> LINT; {INT, DINT} <-> LINT"],
                &[lang.tr("Bit-Strings", "Chaînes de Bits"), "BYTE <-> {INT, DINT, USINT, BOOL}; WORD <-> {INT, DINT, UINT}; DWORD <-> {DINT, UDINT}; LWORD <-> {LINT, ULINT}"],
                &[lang.tr("String Formatting & Parsing", "Chaînes <-> Valeurs"), lang.tr("{INT, DINT, REAL, LREAL, BOOL, TIME} <-> STRING (12 pairs)", "{INT, DINT, REAL, LREAL, BOOL, TIME} <-> STRING (12 paires)")],
            ],
        ),
        code_snippet(ST_EXAMPLE_STRING_BIT),
    ]
    .spacing(12)
    .into()
}

// ---------------------------------------------------------------------------
// 5. Function Block Diagram (FBD)
// ---------------------------------------------------------------------------

pub(super) fn render_fbd_standard_blocks<'a, Message: 'a>(
    lang: UiLanguage,
) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Standard Function Blocks (Timers, Counters, Analog & Triggers)",
                "Blocs Fonctionnels Standards (Temporisateurs, Compteurs & Analogique)"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "FerritePLC provides 19 stateful Standard Function Blocks (14 general-purpose blocks below + 5 PID/corrector variants). Register shared instances in `Symbols & Config` or drop them directly onto an FBD canvas via the Function Block Library.",
            "FerritePLC intègre 19 Blocs Fonctionnels Standards avec état interne (14 blocs ci-dessous + 5 variantes PID/correcteurs). Déclarez vos instances partagées dans `Symboles & Config` ou insérez-les depuis la Bibliothèque de Blocs."
        )),
        callout_box(
            lang.tr("Direct On-Canvas FBD Editing", "Édition Directe sur le Canvas FBD"),
            lang.tr(
                "Click any block ID, input expression, or output target on the block to edit inline (`Enter` commits, `Esc` cancels). Click the header kind badge to switch block type, use `+ pin` / `×` on variadic gates (AND, OR, XOR, ADD, MUL), drag an output pin circle onto a target block/pin to draw a live Bezier wire, and right-click a pin row to unlink or a header to delete the block.",
                "Cliquez sur l'ID d'un bloc, une entrée ou une cible de sortie pour l'éditer sur place (`Entrée` valide, `Échap` annule). Cliquez sur le badge d'en-tête pour changer de type, utilisez `+ pin` / `×` sur les portes variadiques, glissez d'une broche de sortie vers un bloc cible pour tracer un fil de Bézier, et faites un clic droit pour débrancher ou supprimer."
            ),
            StudioTheme::ACCENT_CYAN,
        ),
        section_title(lang.tr("Timers & Oscillators (TON, TOF, TP, BLINK)", "Temporisateurs & Oscillateurs")),
        symbol_card(
            "TON / TOF / TP",
            lang.tr("IEC Timers (On-Delay, Off-Delay, Pulse)", "Temporisateurs CEI (Travail, Repos, Impulsion)"),
            "IN: BOOL, PT: TIME (1000ms) -> Q: BOOL, ET: TIME",
            lang.tr(
                "TON delays Q=TRUE while IN stays TRUE. TOF holds Q=TRUE for PT after IN falls FALSE. TP emits a fixed-width PT pulse on rising IN.",
                "TON retarde Q=VRAI tant que IN reste VRAI. TOF maintient Q=VRAI pendant PT après retombée de IN. TP génère une impulsion fixe de durée PT.",
            ),
            "Timer1(IN := Start_Sensor, PT := T#5s, Q => Pump_Cmd);",
        ),
        symbol_card(
            "BLINK",
            lang.tr("Asymmetric Square-Wave Oscillator", "Oscillateur Rectangulaire Asymétrique"),
            "ENABLE (IN): BOOL, TIMELOW: TIME (500ms), TIMEHIGH: TIME (500ms) -> OUT (Q): BOOL, ET: TIME",
            lang.tr(
                "Generates a periodic square wave starting HIGH when ENABLE is TRUE. Supports independent HIGH and LOW durations.",
                "Génère un signal carré périodique démarrant à l'état HAUT lorsque ENABLE est VRAI, avec durées HAUT/BAS indépendantes.",
            ),
            "Beacon_Clk(ENABLE := Alarm_Active, TIMELOW := T#400ms, TIMEHIGH := T#600ms);",
        ),
        section_title(lang.tr("Counters, Edge Triggers & Bistables", "Compteurs, Détecteurs de Front & Bascules")),
        symbol_card(
            "CTU / CTD / CTUD",
            lang.tr("Up, Down & Up/Down Counters", "Compteurs, Décompteurs & Compteurs-Décompteurs"),
            "CTU: CU, R, PV -> Q, CV | CTD: CD, LD, PV -> Q, CV | CTUD: CU, CD, R, LD, PV -> QU (Q), QD, CV",
            lang.tr(
                "Saturating INT counters triggered on rising edges. In CTUD, R (reset to 0) has priority over LD (load PV), and QU = (CV >= PV), QD = (CV <= 0).",
                "Compteurs INT saturants sur fronts montants. Dans CTUD, R (remise à 0) prime sur LD (chargement de PV) ; QU = (CV >= PV) et QD = (CV <= 0).",
            ),
            "Batch_Cnt(CU := In_Sensor, CD := Out_Sensor, R := Reset_Cmd, PV := 50);",
        ),
        symbol_card(
            "R_TRIG / F_TRIG",
            lang.tr("Edge Trigger Detectors", "Détecteurs de Front Montant / Descendant"),
            "CLK (IN): BOOL -> Q: BOOL",
            lang.tr(
                "Outputs a single-scan TRUE pulse on Q when CLK transitions 0->1 (R_TRIG) or 1->0 (F_TRIG).",
                "Émet une impulsion d'un cycle sur Q lors d'un front montant (R_TRIG) ou descendant (F_TRIG) sur CLK.",
            ),
            "Edge1(CLK := Button_Pin, Q => One_Shot);",
        ),
        symbol_card(
            "SR / RS",
            lang.tr("Bistable Latches", "Bascules Bistables (SR / RS)"),
            "SR: S1 (S), R -> Q1 (Q)  |  RS: S, R1 (R) -> Q1 (Q)",
            lang.tr(
                "SR is Set-dominant: Q1 = S1 OR (NOT R AND Q1). RS is Reset-dominant: Q1 = NOT R1 AND (S OR Q1).",
                "SR est à priorité Enclenchement (Set). RS est à priorité Déclenchement (Reset).",
            ),
            "Safety_Latch(S := Start_PB, R1 := E_Stop, Q1 => Motor_Latch);",
        ),
        section_title(lang.tr("Analog Conditioning Blocks", "Blocs de Conditionnement Analogique")),
        symbol_card(
            "HYSTERESIS",
            lang.tr("Schmitt Trigger Deadband Comparator", "Comparateur à Hystérésis"),
            "IN: REAL, HIGH: REAL (80.0), LOW: REAL (20.0) -> OUT (Q): BOOL",
            lang.tr(
                "Sets OUT = TRUE when IN > HIGH and OUT = FALSE when IN < LOW; holds previous state inside [LOW, HIGH] to prevent chatter.",
                "Passe OUT à VRAI si IN > HIGH et à FAUX si IN < LOW ; mémorise l'état précédent dans la zone morte [LOW, HIGH].",
            ),
            "Temp_Ctrl(IN := Tank_Temp, HIGH := 75.0, LOW := 65.0, OUT => Cooler_On);",
        ),
        symbol_card(
            "RAMP_REAL",
            lang.tr("Slew-Rate Limiter", "Limiteur de Pente (Rampe)"),
            "IN: REAL, ASCEND: REAL (10.0/s), DESCEND: REAL (10.0/s), RESET (R): BOOL -> OUT: REAL, Q: BOOL",
            lang.tr(
                "Limits rate of change of OUT toward IN using ASCEND and DESCEND slopes (units/sec). RESET snaps OUT := IN immediately; Q is TRUE once |OUT - IN| <= 1e-5.",
                "Limite la vitesse de variation de OUT vers IN selon les pentes ASCEND et DESCEND (unités/s). RESET force OUT := IN ; Q vaut VRAI à l'atteinte de la cible.",
            ),
            "Valve_Ramp(IN := Target_Pct, ASCEND := 20.0, DESCEND := 30.0);",
        ),
        symbol_card(
            "SCALE_LIN",
            lang.tr("Clamped Linear Analog Scaler", "Mise à l'Échelle Linéaire Bornée"),
            "IN: REAL, IN_MIN (0.0), IN_MAX (100.0), OUT_MIN (0.0), OUT_MAX (100.0) -> OUT: REAL, ERR (Q): BOOL",
            lang.tr(
                "Maps IN linearly from [IN_MIN, IN_MAX] to [OUT_MIN, OUT_MAX] and clamps outside bounds. ERR turns TRUE if |IN_MAX - IN_MIN| < 1e-9 or IN is out of range.",
                "Convertit linéairement IN de [IN_MIN, IN_MAX] vers [OUT_MIN, OUT_MAX] avec écrêtage. ERR signale une plage nulle ou un dépassement d'entrée.",
            ),
            "Analog_Scale(IN := Raw_mA, IN_MIN := 4.0, IN_MAX := 20.0, OUT_MIN := 0.0, OUT_MAX := 100.0);",
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_fbd_pid<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Correctors & PID Closed-Loop Controllers",
                "Correcteurs & Régulateurs Boucle Fermée PID"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "FerritePLC includes five industrial corrector Function Blocks (`P`, `PI`, `PID_PARALLEL`, `PID_SERIES`, `PID_MIXED` / alias `PID`) with anti-windup integral clamping, configurable output bounds, and either SP-PV or direct ERR error mode.",
            "FerritePLC propose cinq blocs correcteurs industriels (`P`, `PI`, `PID_PARALLEL`, `PID_SERIES`, `PID_MIXED` / alias `PID`) avec anti-emballement d'intégrale, saturation de sortie et mode erreur directe ou SP-PV."
        )),
        section_title(lang.tr("The 5 Corrector Forms", "Les 5 Structures de Correcteurs")),
        table_card(
            &[
                lang.tr("FB Kind", "Type de Bloc"),
                lang.tr("Control Law", "Loi de Commande"),
            ],
            &[
                &["P", "u = Kp * e"],
                &["PI", "u = Kp * (e + integral / Ti)"],
                &["PID_PARALLEL", "u = Kp * e + integral / Ti + Td * de/dt"],
                &["PID_SERIES", "u = Kp * ((1 + Td/Ti) * e + integral / Ti + Td * de/dt)"],
                &["PID_MIXED (PID)", "u = Kp * (e + integral / Ti + Td * de/dt)"],
            ],
        ),
        section_title(lang.tr("Verified Corrector Pinout (fb.rs)", "Brochage Vérifié des Correcteurs")),
        table_card(
            &[
                lang.tr("Pin (Aliases)", "Broche (Alias)"),
                lang.tr("Dir / Type", "Sens / Type"),
                lang.tr("Default & Behavior", "Défaut & Comportement"),
            ],
            &[
                &["EN (IN)", "In / BOOL", lang.tr("Default TRUE. When FALSE (or R=TRUE), resets integral/prev_err and sets OUT=0, Q=FALSE.", "VRAI par défaut. Si FAUX (ou R=VRAI), réinitialise le correcteur et met OUT=0, Q=FAUX.")],
                &["R (RESET)", "In / BOOL", lang.tr("Default FALSE. Resets corrector state and zeroes output.", "FAUX par défaut. Réinitialise l'état interne et remet OUT à zéro.")],
                &["SP / PV", "In / REAL", lang.tr("Setpoint & Process Variable (0.0). Writing SP or PV selects e = SP - PV mode.", "Consigne & Mesure (0.0). Écrire SP ou PV active le mode e = SP - PV.")],
                &["ERR", "In / REAL", lang.tr("Direct error input (0.0). Writing ERR switches to direct error mode (e = ERR).", "Erreur directe (0.0). Écrire ERR bascule en mode erreur directe.")],
                &["KP (GAIN)", "In / REAL", lang.tr("Proportional gain (default 2.0).", "Gain proportionnel (2.0 par défaut).")],
                &["TI / TD", "In / REAL or TIME", lang.tr("Integral (default 5.0 s) & Derivative (default 0.5 s) times. Accepts REAL seconds or TIME ms.", "Temps intégral (5.0 s) et dérivé (0.5 s). Accepte REAL (s) ou TIME (ms).")],
                &["OUT_MIN / OUT_MAX", "In / REAL", lang.tr("Output saturation bounds (defaults -1000.0 .. +1000.0).", "Bornes de saturation de sortie (-1000.0 .. +1000.0 par défaut).")],
                &["OUT / Q", "Out / REAL, BOOL", lang.tr("Clamped control output OUT and active status Q. Bind `OUT` (not `CV`) in FBD networks.", "Grandeur réglante bornée OUT et état actif Q. Câblez `OUT` (et non `CV`) en FBD.")],
            ],
        ),
        callout_box(
            lang.tr("Anti-Windup & Manual Override", "Anti-Emballement & Mode Manuel"),
            lang.tr(
                "The forward-Euler integral accumulator is clamped proportionally to `(OUT_MAX - OUT_MIN) * Ti / Kp` to prevent windup. Manual/Auto override is handled externally in your FBD/ST logic (for example with `SEL` and `R` reset), as there are no built-in `MAN`/`MAN_VAL` pins.",
                "L'intégrateur est borné proportionnellement à `(OUT_MAX - OUT_MIN) * Ti / Kp` contre l'emballement. Un basculement Manuel/Auto se réalise dans la logique utilisateur (par ex. via `SEL` et `R`), le bloc n'ayant pas de broches `MAN`/`MAN_VAL`."
            ),
            StudioTheme::ACCENT_CYAN,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_fbd_logic_math<'a, Message: 'a>(lang: UiLanguage) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "FBD Logic, Comparison & Math Blocks",
                "Blocs Logiques, Comparaisons & Calculs FBD"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "FBD networks combine 4 boolean gates, 6 relational comparators, and 4 arithmetic blocks. There are no separate Input, Output, or Constant block kinds: inputs are bound inline on block pins (`Value` or `Link` wires), and results write directly via block output pin maps.",
            "Les réseaux FBD combinent 4 portes logiques, 6 comparateurs et 4 blocs arithmétiques. Il n'existe pas de blocs Entrée/Sortie/Constante séparés : les valeurs et variables se lient directement sur les broches des blocs."
        )),
        section_title(lang.tr("Elementary Primitive Blocks (14)", "Blocs Primitifs Élémentaires (14)")),
        table_card(
            &[
                lang.tr("Family", "Famille"),
                lang.tr("Blocks", "Blocs"),
                lang.tr("Pin Rules", "Règles de Broches"),
            ],
            &[
                &[
                    lang.tr("Logic Gates", "Portes Logiques"),
                    "AND, OR, XOR, NOT",
                    lang.tr(
                        "NOT requires 1 input (`IN -> OUT`). AND/OR/XOR accept >= 2 variadic inputs (`+ pin` / `×` on canvas).",
                        "NOT exige 1 entrée (`IN -> OUT`). AND/OR/XOR acceptent >= 2 entrées variadiques (`+ pin` / `×`).",
                    ),
                ],
                &[
                    lang.tr("Comparators", "Comparateurs"),
                    "EQ, NE, GT, GE, LT, LE",
                    lang.tr(
                        "Accept >= 2 inputs and output BOOL on `OUT` (or `Q`/`Q1`).",
                        "Acceptent >= 2 entrées et produisent un BOOL sur `OUT` (ou `Q`/`Q1`).",
                    ),
                ],
                &[
                    lang.tr("Arithmetic", "Arithmétique"),
                    "ADD, SUB, MUL, DIV",
                    lang.tr(
                        "Accept >= 2 inputs (ADD/MUL support `+ pin` / `×`). DIV guards against zero divisors.",
                        "Acceptent >= 2 entrées (ADD/MUL ont `+ pin` / `×`). DIV protège contre la division par zéro.",
                    ),
                ],
            ],
        ),
        callout_box(
            lang.tr(
                "Topological Execution, Loop Detection & Pin Ordering",
                "Tri Topologique, Boucles & Ordre des Broches"
            ),
            lang.tr(
                "Blocks execute in topological order of wire `Link` dependencies; combinational wire cycles are rejected at validation (`CombinationalLoop`), whereas tag-mediated feedback across scans (`Block A -> Tag X -> Block B`) is permitted. Note that variadic pin names sort lexicographically (`IN10` before `IN2`).",
                "Les blocs s'exécutent dans l'ordre topologique des liens ; les boucles purement câblées sont rejetées (`CombinationalLoop`), tandis que le bouclage via variable (`Bloc A -> Tag X -> Bloc B`) est autorisé. Note : les noms de broches sont triés lexicographiquement (`IN10` avant `IN2`)."
            ),
            StudioTheme::ACCENT_INDIGO,
        ),
    ]
    .spacing(12)
    .into()
}

pub(super) fn render_fbd_custom_composite<'a, Message: 'a>(
    lang: UiLanguage,
) -> Element<'a, Message> {
    column![
        topic_header(
            lang.tr(
                "Custom ST Blocks & Composite Function Blocks",
                "Blocs ST Personnalisés & Blocs Composites"
            ),
            &[Availability::StudioGui, Availability::RustLibrary],
            lang,
        ),
        paragraph(lang.tr(
            "Build reusable custom Function Blocks in Structured Text from the Function Block Library window (`Panels -> Function Block Library` or `Library...` in an FBD tab).",
            "Créez des Blocs Fonctionnels personnalisés en Texte Structuré depuis la fenêtre Bibliothèque de Blocs (`Panneaux -> Bibliothèque de Blocs Fonctionnels` ou `Bibliothèque...` en FBD)."
        )),
        section_title(lang.tr("How Custom FBD Blocks Work", "Fonctionnement des Blocs Personnalisés")),
        table_card(
            &[
                lang.tr("Stage", "Étape"),
                lang.tr("Actual Studio & Runtime Behavior", "Comportement Réel Studio & Moteur"),
            ],
            &[
                &[
                    lang.tr("1. Author in Library", "1. Création en Bibliothèque"),
                    lang.tr(
                        "Define block Name, Description, comma-separated Input/Output pin names, and live-validated ST logic in the Library builder form.",
                        "Définissez nom, description, noms de broches d'entrée/sortie séparés par des virgules et code ST validé en direct.",
                    ),
                ],
                &[
                    lang.tr("2. Persistent Storage", "2. Stockage Persistant"),
                    lang.tr(
                        "Saved globally in your user config (`custom_fbd_library.json` under %APPDATA%\\FerritePLC\\ or ~/.ferrite_plc/), available across all projects.",
                        "Enregistré dans la configuration utilisateur (`custom_fbd_library.json`), réutilisable dans tous vos projets.",
                    ),
                ],
                &[
                    lang.tr("3. Instantiate on Canvas", "3. Instanciation sur Canvas"),
                    lang.tr(
                        "Clicking `+ Add` copies the `CompositeFbDef` (including `st_code`) into that FBD POU's `.fbd.json` `composites` list so the project remains self-contained. Supports `Edit` and Delete.",
                        "Cliquer `+ Ajouter` copie la définition `CompositeFbDef` dans la section `composites` du `.fbd.json` pour garder le projet autonome. Gère `Modifier` et la suppression.",
                    ),
                ],
                &[
                    lang.tr("4. Nested Sub-Diagrams", "4. Sous-Schémas Imbriqués"),
                    lang.tr(
                        "At the engine level (`ferrite-lang-fbd`), a `CompositeFbDef` can also embed a nested `blocks` FBD sub-graph executed in an isolated sub-context (self-recursion is rejected).",
                        "Au niveau moteur (`ferrite-lang-fbd`), un `CompositeFbDef` peut aussi contenir un sous-graphe `blocks` exécuté dans un contexte isolé.",
                    ),
                ],
            ],
        ),
        callout_box(
            lang.tr("Editing Custom Blocks", "Modification des Blocs Personnalisés"),
            lang.tr(
                "To inspect or edit a custom ST block's logic or pins, use `Edit` inside the Function Block Library window (there is no double-click sub-diagram tab on the FBD canvas).",
                "Pour modifier la logique ou les broches d'un bloc personnalisé, utilisez le bouton `Modifier` dans la Bibliothèque de Blocs (il n'y a pas d'onglet par double-clic sur le canvas FBD)."
            ),
            StudioTheme::ACCENT_AMBER,
        ),
    ]
    .spacing(12)
    .into()
}
