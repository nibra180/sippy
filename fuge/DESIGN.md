# Fuge: Gestaltungsregeln

Fuge ist das gemeinsame Design-System der eigenen Web-Apps, entstanden aus Pult und Kadenz. Diese Datei ist eine Kopie aus dem Fuge-Repository. Änderungen an den Regeln gehören dorthin, nicht in das Projekt.

Ein Projekt führt diese Dateien mit:

| Datei | Inhalt |
|---|---|
| `fuge.json` | Eingaben des Projekts: Akzent, Datenreihen, Profil, Ordner |
| `tokens.css` | Farben und Maße als Variablen, erzeugt aus `fuge.json` |
| `base.css` | Bausteine für beide Profile |
| `kiosk.css` oder `app.css` | das Profil des Projekts |
| `fonts.css`, `fonts/` | Schrift Inter, lokal ausgeliefert |
| `theme.js` | Wechsel von Farbschema und Kontrast |
| `fuge.mjs` | erzeugt `tokens.css` und prüft das Projekt |

Nur `fuge.json` gehört dem Projekt. Die übrigen Dateien bleiben unverändert, eigene Stile stehen in eigenen Dateien oder Komponenten.

## Grundsätze

1. **Flächen trennen sich über Helligkeit.** Seite (`--bg`), Karte (`--card`) und Kasten in der Karte (`--raised`) haben keinen Rahmen. `--frame` ist durchsichtig, hält den Platz des Rahmens frei und wird erst bei hohem Kontrast sichtbar. Linien (`--line`) trennen Einträge innerhalb einer Fläche. Einen Rahmen tragen nur Eingabefelder, Marken (`.tag`) und Zustände mit Bedeutung wie Auswahl oder Gefahr. Knöpfe haben nie einen Rahmen: Sie tragen entweder eine Fläche oder sind nackt und bekommen die Fläche erst beim Drücken oder Überfahren.
2. **Text hat zwei Stufen.** `--text` und `--muted`. `--dim` ist für Punkte und inaktive Balken, nie für Schrift.
3. **Farbe trägt Bedeutung.** Der Akzent steht für Auswahl, Links und „jetzt“. `--ok`, `--warn` und `--bad` stehen für Zustände. Reihenfarben stehen für Daten. Alles andere ist neutral, auch Balken: Sie füllen sich in Textfarbe und werden erst ab einer Warnstufe farbig.
4. **Flächen in der Seite haben keinen Schatten.** Den einen Schatten `--float` tragen nur Ebenen, die über dem Inhalt schweben: `.pop`, eigene Menüs und `dialog.modal`. Sie bekommen dazu eine Linie in `--line-strong`, weil der Schatten im Dunkeln kaum zu sehen ist. Erlaubt sind außerdem Ringe wie `0 0 0 1px var(--line)`. Dekorative Verläufe gibt es nicht.
5. **Höchstens eine Hauptaktion je Ansicht.** Sie ist ein Knopf in Textfarbe (`.btn.primary`). Alle anderen Knöpfe sind leise. Eine Ansicht, die nur anzeigt, hat keine.
6. **Farben stehen nur in `tokens.css`.** Überall sonst als `var(--…)`. Braucht das Projekt eine neue Farbe, kommt sie in `fuge.json` unter `series` oder `custom`.

## Farben

| Variable | Zweck |
|---|---|
| `--bg`, `--card`, `--raised` | Seite, Karte, Kasten in der Karte |
| `--lift` | Fläche für Bedienelemente auf dem aktuellen Untergrund. Karte und Kasten setzen sie selbst, Bausteine lesen sie nur. |
| `--frame` | Rahmen von Flächen, durchsichtig außer bei hohem Kontrast |
| `--line`, `--line-strong` | Trennlinien, Rahmen von Feldern und Marken, Rand schwebender Ebenen |
| `--track` | Schiene von Balken und Schaltern |
| `--press` | liegt beim Antippen oder Überfahren über einer Fläche |
| `--scrim` | Abdunkelung hinter einer Detailansicht |
| `--float` | Schatten schwebender Ebenen, als Wert für `box-shadow` |
| `--text`, `--muted` | die beiden Textstufen |
| `--dim` | Punkte und inaktive Balken |
| `--text-press` | gedrückter Zustand von `.btn.primary` |
| `--accent`, `--on-accent`, `--accent-soft` | Akzent als Schrift oder Fläche, Schrift darauf, weicher Hintergrund für Gewähltes |
| `--ok`, `--warn`, `--bad` | Zustände, als Schrift lesbar |
| `--ok-soft`, `--warn-soft`, `--bad-soft` | weiche Hintergründe dazu |
| `--warn-dot` | Warnfarbe für `.dot.warn`. `--warn` ist für Schrift abgedunkelt und sähe als Punkt im Hellen braun aus. |

Alle Farben stehen in OKLCH. Gleiche Helligkeit sieht dort über alle Farbtöne gleich hell aus. Den Hex-Wert nennt `tokens.css` als Kommentar, etwa für `<meta name="theme-color">`.

Der Akzent ist je Projekt frei: `"accent": { "hue": 275 }` in `fuge.json`. Helligkeit und Sättigung legt Fuge fest, damit die Kontraste bei jedem Farbton halten.

Datenreihen bekommen je Schema dieselbe Helligkeit, damit keine lauter wirkt als die andere:

```json
"series": { "sport-rad": 264, "sport-lauf": 300, "sonstiges": "neutral" }
```

Farben mit eigener Abstufung, etwa Leistungszonen, stehen unter `custom` mit festen Werten je Schema. `contrast` verlangt einen Mindestkontrast zur Karte:

```json
"custom": { "z5": { "light": [0.67, 0.16, 70], "dark": [0.8, 0.16, 70], "contrast": 3 } }
```

Nach jeder Änderung an `fuge.json`: `node fuge/fuge.mjs tokens`.

## Schrift

Inter, Grundgröße 14 px. Schriftgrößen sind ganze Pixel und nie kleiner als 12.

| Variable | Größe | Verwendung |
|---|---|---|
| `--fs-xs` | 12 px | Kartentitel, Marken, Achsen, Nebenangaben |
| `--fs-sm` | 13 px | Nebentext, Knöpfe, Felder |
| `--fs-md` | 14 px | Fließtext |
| `--fs-lg` | 16 px | `h3`, Abschnittstitel über einer Karte, Titel einer Detailansicht |
| `--fs-xl` | 20 px | `h2`, Kennzahlen |
| `--fs-2xl` | 28 px | `h1` |

Größere Schrift gibt es nur für die eine Zahl, um die es in einer Karte geht (`.big` mit 40 px, Uhren und Timer mit `clamp()`).

Gewichte: 400 für Text, 500 für Überschriften, Titel, Beschriftungen und große Zahlen, 600 nur für Betonung im Fließtext (`<b>`, `<strong>`). Kein 700. Überschriften heben sich über Größe und Helligkeit ab, nicht über Fettung. Große Zahlen laufen enger (`letter-spacing` −0,035em bis −0,045em), Überschriften leicht enger (−0,01em bis −0,02em).

Zahlen, die untereinander stehen oder sich ändern, bekommen `.num` für Ziffern gleicher Breite.

Die Einheit hinter einer Kennzahl steht immer klein und gedämpft in `<small>`. Das gilt für `.big` und `.facts`, auch bei Zeiten: `191 <small>W</small>`, `1:10 <small>h</small>`. Zwischen Wert und Einheit steht ein Leerzeichen im Markup, damit vorgelesener und kopierter Text „191 W“ lautet. Den sichtbaren Abstand regelt das CSS. Eine Einheit mit Schrägstrich schließt ohne Leerzeichen an: `6:02<small>/km</small>`. Fehlt der Wert, steht ein Strich ohne Einheit. Ein Formatierer liefert Wert und Einheit getrennt.

Statt einer Einheit darf `<small>` eine kurze Einordnung tragen, etwa „neutral“ hinter einer Formzahl. Zahlen in Zeilen, Listen, Balkenbeschriftungen, Tabellen und im Fließtext sind keine Kennzahlen in diesem Sinn und behalten ihre Einheit in normaler Größe.

## Maße und Bewegung

Radien: `--r-xs` 6 px, `--r-sm` 8 px für Kästen und Felder, `--r-md` 12 px für Karten, `--r-lg` 16 px für Detailansichten, `--r-full` für Knöpfe, Chips und Marken. Balken und kleine Farbmarken haben 2 px oder 4 px, Kreise 50 %.

Abstände: `--gap` 12 px zwischen Karten, `--pad` 16 px in Karten. Innerhalb von Bausteinen 4, 6, 8, 12 und 16 px.

Bewegung: `--fast` (0,15 s) für Zustandswechsel, `--slow` (0,8 s) für Balken und den Schemawechsel, `--ease-out` für alles, was sich über den Bildschirm bewegt. Ein Hover- oder gedrückter Zustand erscheint sofort und blendet in `--fast` aus: Die Dauer steht am Ruhezustand, der Zustand selbst setzt `transition-duration: 0s`. Diagramme zeichnen ohne Animation.

## Bausteine

| Klasse | Verwendung |
|---|---|
| `.card` | Karte. `.selected` und `.alert` färben den Rahmen. |
| `.label` | Titel einer Karte, mit `.right` für eine Angabe am rechten Rand. Ein `.dot` davor ist freiwillig und sinnvoll, wenn er einen Zustand zeigt. Die Klasse darf auf einer Überschrift sitzen: `<h2 class="label">`. |
| `.box` | Kasten in einer Karte. `.selected` für den aktuellen Eintrag. |
| `.stack` | Blöcke untereinander mit 12 px Abstand, etwa der Inhalt einer Karte: `<section class="card stack">` |
| `.line` | Elemente nebeneinander, die bei Platzmangel umbrechen: Knöpfe, Marken, ein Titel mit Angabe |
| `.rows` | Einträge untereinander, durch Linien getrennt |
| `.big` | die eine große Zahl einer Karte, Einheit oder Einordnung in `<small>` |
| `.facts` | Kennzahlen nebeneinander: `<b>` für den Wert, darin `<small>` für die Einheit, `<span>` für die Beschriftung |
| `.meter`, `.track`, `.fill` | Balken mit Beschriftung. `.fill.warn`, `.fill.bad`, `.fill.off`. |
| `table.data` | Tabelle. `.r` richtet Zahlenspalten rechts aus. |
| `.btn` | Knopf mit Fläche. `.primary` für die Hauptaktion, `.ghost` ohne Fläche für Nebenaktionen, `.danger`, `.lg`. Im Profil App zusätzlich `.sm` mit 28 px für Kopfzeilen und Werkzeugleisten. |
| `.icon-btn` | runder Knopf nur mit Icon, ohne Fläche und ohne Rahmen, braucht `aria-label`. `.filled` gibt ihm eine Fläche. Auf Geräten ohne Hover bekommt er sie von selbst. Im Profil App auch `.sm`. |
| `.chip` in `.chips` | Filter und Mehrfachauswahl, gewählt über `aria-pressed="true"`. `.off` für Abgewähltes. |
| `.segments` | Umschalter zwischen Ansichten oder Werten, auch als Navigation. Aktiv über `aria-pressed`, `aria-current` oder `aria-selected`. `.full` füllt die Breite, `.full-phone` im Profil App nur unter 720 px. |
| `.toggle` mit `.switch` | Schalter als `<button role="switch" aria-checked>` |
| `.nav` | Seitenleiste oder Abschnittsliste aus Links mit 16 px großem Icon. Aktiv über `aria-current`. `.nav-title` gruppiert, `.count` steht am rechten Rand. |
| `.card.settings` mit `.setting` | Einstellungen als Zeilen: links `<b>` als Titel und bei Bedarf `<span>` als Hinweis, rechts das Bedienelement. Der Abschnittstitel steht als `<h3>` über der Karte. Bei einem Schalter ist die ganze Zeile der Knopf. |
| `.list` mit `.list-head`, `.list-row` | Liste aus 44 px hohen Zeilen ohne Trennlinien. Der Gruppenkopf trägt Titel und `.count`. In der Zeile nimmt der Titel in `<b>` den freien Platz, alles danach steht rechts. |
| `.field`, `.input` | Beschriftetes Eingabefeld. Fehler über `aria-invalid="true"` und `.error`. |
| `.pill` | Marke für einen Zustand, ohne Bedienung. `.accent`, `.ok`, `.warn`, `.bad`. |
| `.tag` | Marke für eine Kategorie: Rahmen, neutraler Text und ein `.dot` in der Reihenfarbe (`style="--c: var(--s1)"`). Reihenfarben stehen nie als Schrift, sie sind nur als Fläche geprüft. |
| `.count` | Anzahl hinter einem Titel |
| `.dot` | Zustandspunkt. `.ok`, `.warn`, `.bad`, `.accent`, oder eine Reihenfarbe über `--c`. |
| `.mark` | eckige Farbmarke vor einem Eintrag in Tabellen und Listen, Farbe über `style="--c: var(--z3)"` |
| `.legend` | Legende über einem Diagramm: `<ul class="legend"><li style="--c: var(--s1)"><i></i>Rad</li></ul>`. `<i class="dashed">` steht für eine gestrichelte Linie. |
| `dialog.modal` | Detailansicht mit `.modal-head`. Öffnen mit `showModal()`. |
| `.pop` | schwebender Hinweis oder Menü, mit `--float` |
| `.empty` | Leerzustand |
| `.sub`, `.muted`, `.num`, `.sr-only` | Nebentext, gedämpft, Tabellenziffern, nur für Screenreader |

Die Klassen sind global. Ein Projekt, das einen dieser Namen schon mit eigener Bedeutung nutzt, benennt seine Klasse um. Die Prüfung erkennt das nicht.

Die Vorschau im Fuge-Repository (`preview/index.html`) zeigt alle Bausteine in allen Schemata. Fehlt ein Baustein, entsteht er im Projekt aus den Variablen. Braucht ihn ein zweites Projekt, wandert er nach Fuge.

## Profile

**Kiosk** ist für feste Bildschirme mit Touch. Die Seite scrollt nicht, `.screen` ist eine Ansicht in voller Höhe, `.grid` füllt sie mit `--cols` Spalten, Listen scrollen in ihrer Karte (`.scroll`). Es gibt keine Hover-Zustände, Text lässt sich nicht markieren, Knöpfe und Felder sind 34 px hoch statt 32. Tippflächen kleiner Elemente vergrößert ein unsichtbares `::after`.

**App** ist für Seiten, die scrollen und auf Telefon wie Monitor laufen. `.wrap` begrenzt die Breite auf 1280 px, der eine Umbruchpunkt liegt bei 720 px. Hover steht in `@media (hover: hover)`. `.grid` bricht Karten von selbst um, und die Karten einer Zeile sind gleich hoch. `.grid.two` begrenzt auf zwei Spalten, für Seiten mit wenigen breiten Karten. `.wide` an einem Kind nimmt die ganze Zeile.

Bis fünf Bereiche stehen als `.segments.full-phone` im Kopf der Seite, damit die Navigation auf dem Telefon die Breite füllt, statt überzulaufen. Ab sechs Bereichen setzt `.shell` eine 244 px breite `.nav` links neben den Inhalt, unter 720 px wird sie zur waagerechten Zeile darüber. Den Kopf selbst (Marke, Navigation, Knöpfe) baut das Projekt.

Der Fokusring (`:focus-visible`, 2 px Akzent) gilt in beiden Profilen und bleibt sichtbar.

## Farbschema und Kontrast

Es gibt hell und dunkel, jeweils normal und mit hohem Kontrast. `data-theme="light|dark"` und `data-contrast="high"` stehen am `<html>`-Element. Dieser Schnipsel im Seitenkopf setzt beides vor dem ersten Zeichnen, sonst blitzt beim Laden das falsche Schema auf. Er färbt auch die Leiste des Browsers über `theme-color`. `node fuge/fuge.mjs head` gibt ihn mit den Farben des Projekts aus:

```html
<meta name="color-scheme" content="light dark">
<meta name="theme-color" content="#f2f3f7">
<script>
	(() => {
		let theme = null;
		let contrast = null;
		try {
			theme = localStorage.getItem('fuge-theme');
			contrast = localStorage.getItem('fuge-contrast');
		} catch {}
		if (theme !== 'light' && theme !== 'dark') theme = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
		document.documentElement.dataset.theme = theme;
		if (contrast === 'high') document.documentElement.dataset.contrast = 'high';
		document.querySelector('meta[name="theme-color"]').content = theme === 'dark' ? '#0d0e11' : '#f2f3f7';
	})();
</script>
```

`theme.js` liefert `theme()`, `setTheme('system' | 'light' | 'dark')`, `setContrast('normal' | 'high')`, `onThemeChange(fn)` und `toHex(farbe)`. Die Datei trägt ihre Typen als JSDoc und besteht eine strenge Typprüfung. Sobald das Modul geladen ist, hält es `theme-color` aktuell, auch bei hohem Kontrast. Das Meta darf dafür kein `media`-Attribut tragen.

Ein Framework spiegelt den Stand in seinen eigenen reaktiven Zustand: einmal `theme()` lesen, dann über `onThemeChange` nachführen. Die Speicherschlüssel heißen `fuge-theme` und `fuge-contrast`.

`color-scheme` steht nur in `tokens.css`. Das helle Schema setzt dort `only light`, weil der WebView eines Android-Tablets helle Flächen sonst bei dunklem Systemdesign selbst dunkel einfärbt.

## Icons

Alle Icons stammen aus einem Satz: Lucide (lucide.dev, ISC-Lizenz), mit Strichstärke 1,75. Im Fuge-Repository liegt jedes Icon als fertige Zeile unter `icons/<name>.svg`. Kopiere den Inhalt der Datei unverändert in die Seite. Es gibt keine Icon-Schrift, keine Bibliothek zur Laufzeit und keine selbst gezeichneten Pfade.

Die Namen sind englisch. `icons/index.json` nennt zu jedem Icon Stichwörter, ein Icon je Zeile:

```sh
grep -i notification ~/Private/dev/fuge/icons/index.json
```

Fehlt ein Motiv, nimm das nächstliegende Lucide-Icon. Ohne Zugriff auf das Repository stammt das Icon von lucide.dev und bekommt `stroke-width="1.75"`. Logos und Markenzeichen sind keine Icons und bleiben eigene Grafiken.

Die Größe setzt CSS: 14 px neben Text in einem Knopf, 16 px in Icon-Knöpfen, Navigation und Listen, bis 20 px frei stehend. Ein Icon ohne Text ist nie kleiner als 16 px, sonst sind feine Motive nicht zu erkennen. Die Farbe kommt über `currentColor` vom Text. Gefüllt sind nur Wiedergabe-Symbole wie Play und Pause, dort wird `fill="none"` zu `fill="currentColor"`. Ein Knopf, der nur ein Icon zeigt, braucht `aria-label`.

## Diagramme

Linien 1,5 bis 2 px, kein Achsenrahmen, Gitter in `--line`, Beschriftung in `--muted` mit 12 px. Durchgehende Messreihen haben keine Punkte. Einzelne Messwerte mit Lücken dazwischen, etwa das Gewicht alle paar Tage, behalten ihre Punkte, sonst wären sie unsichtbar.

`--accent` bekommt höchstens ein Diagramm je Ansicht, das mit ihrer Hauptgröße. Alle anderen Diagramme derselben Ansicht und alle weiteren Reihen nehmen Reihenfarben aus `fuge.json`. Hat eine Größe dort noch keine Farbe, bekommt sie einen Eintrag unter `series`, und sie trägt diese Farbe in jeder Ansicht. Eine Ansicht muss kein Diagramm im Akzent haben. Ein Punkt oder eine Marke im Akzent für „jetzt“ oder „dieser Eintrag“ ist keine Reihe und zählt hier nicht mit. Die Legende steht als `.legend` über dem Diagramm.

Diagramme auf einer Zeichenfläche lesen ihre Farben mit `getComputedStyle` aus den Variablen und zeichnen bei einem Wechsel des Schemas neu. Der Browser liefert dort den Text `oklch(…)`. Chart.js 4 versteht ihn. Für eine Bibliothek, die das nicht kann, rechnet `toHex` aus `theme.js` um. Ein Tooltip auf der Zeichenfläche kann `--float` nicht tragen und bekommt stattdessen Fläche `--card` und Rand `--line`.

## Texte

Die Oberfläche ist deutsch, Bezeichner im Code sind englisch. Zeige Bedienelemente und Inhalte, keine Erklärtexte ohne Nutzen für die aktuelle Aufgabe: keine Untertitel unter Überschriften, keine Beschreibung unter jeder Karte, kein Hinweis unter jeder Einstellung. Hilfetexte stehen dort, wo eine Anforderung oder Folge nicht offensichtlich ist. Leerzustände und Fehlermeldungen sind knapp und nennen den nächsten Schritt.

## Prüfen

```sh
node fuge/fuge.mjs check
```

Die Prüfung rechnet die Kontraste der Palette nach, vergleicht `tokens.css` mit `fuge.json` und sucht in den Ordnern aus `"check"` nach:

- festen Farben außerhalb von `tokens.css`, in CSS, `style`-Attributen und SVG-Attributen
- Schriftgrößen unter 12 px oder mit Nachkommastelle
- Schriftgewichten außer 400, 500 und 600
- Radien außerhalb der Skala
- Schatten außer `var(--float)`, `var(--ok-glow)` und Ringen
- einem eigenen `color-scheme`
- Icons mit einer anderen Strichstärke als 1,75
- `var(--name)` ohne Ersatzwert, dessen Name weder `tokens.css` noch das Projekt setzt

Sie liest `.css`, `.html`, `.svelte`, `.vue` und `.astro`. Farben in JavaScript sieht sie nicht, dort gilt die Regel trotzdem.

Eine begründete Ausnahme bekommt in derselben Zeile den Kommentar `fuge-ignore` mit dem Grund:

```html
<rect width="48" height="48" fill="#fff" /><!-- fuge-ignore: Logo, in beiden Schemata gleich -->
```

Die Prüfung ersetzt keinen Blick auf die Seite. Nach einer Änderung an der Oberfläche gehört ein Screenshot in hell und dunkel dazu.
