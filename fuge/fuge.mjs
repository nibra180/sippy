#!/usr/bin/env node
/* Fuge: Farbgenerator, Prüfung und Einrichtung in einer Datei ohne Abhängigkeiten.
   Jedes Projekt führt eine Kopie mit und kann damit ohne das Fuge-Repository
   seine tokens.css neu erzeugen und sich selbst prüfen.

   node fuge.mjs tokens [--check]     schreibt oder prüft tokens.css
   node fuge.mjs check [pfade…]       prüft Palette, tokens.css und die Regeln im Code
   node fuge.mjs head                   gibt den Schnipsel für den Seitenkopf aus
   node fuge.mjs init --assets <ordner> --profile kiosk|app
                                        richtet ein Projekt ein oder aktualisiert es
                                        (nur aus dem Fuge-Repository heraus)

   Alle Befehle lesen fuge.json aus dem aktuellen Ordner, mit --config <datei> eine andere. */
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { dirname, extname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const VERSION = '0.3.4';

/* Die Eingaben. Ein Projekt überschreibt in fuge.json nur, was es anders will. */
export const DEFAULTS = {
	/* Schema, das ohne data-theme gilt. */
	default: 'light',
	/* Farbton und Sättigung der grauen Flächen: fast grau, ein Hauch kühl. */
	base: { hue: 264, chroma: 0.005 },
	/* Akzent für Links, Auswahl und „jetzt“. Helligkeit legt Fuge fest. */
	accent: { hue: 264, chroma: 0.2 },
	/* Datenreihen: Name und Farbton, oder "neutral". Alle bekommen dieselbe Helligkeit. */
	series: {},
	/* Eigene Farben: Name und { light: [L, C, H], dark: [L, C, H], contrast?: Mindestkontrast zur Karte }. */
	custom: {}
};

const STATE_HUES = { ok: 150, warn: 65, bad: 25 };

/* Maße, Schrift und Bewegung. Sie hängen weder vom Schema noch vom Projekt ab. */
const STATIC_TOKENS = {
	'r-xs': '6px',
	'r-sm': '8px',
	'r-md': '12px',
	'r-lg': '16px',
	'r-full': '999px',
	'fs-xs': '12px',
	'fs-sm': '13px',
	'fs-md': '14px',
	'fs-lg': '16px',
	'fs-xl': '20px',
	'fs-2xl': '28px',
	gap: '12px',
	pad: '16px',
	fast: '0.15s',
	slow: '0.8s',
	'ease-out': 'cubic-bezier(0.22, 1, 0.36, 1)'
};

export const MODES = ['light', 'dark'];
export const LEVELS = ['normal', 'high'];

// --- OKLCH nach sRGB (Matrizen von Björn Ottosson) -------------------------------------------

function toLinear([l, c, h]) {
	const a = c * Math.cos((h * Math.PI) / 180);
	const b = c * Math.sin((h * Math.PI) / 180);
	const l_ = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
	const m_ = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
	const s_ = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
	return [
		4.0767416621 * l_ - 3.3077115913 * m_ + 0.2309699292 * s_,
		-1.2684380046 * l_ + 2.6097574011 * m_ - 0.3413193965 * s_,
		-0.0041960863 * l_ - 0.7034186147 * m_ + 1.707614701 * s_
	];
}

const inGamut = (color) => toLinear(color).every((value) => value >= -1e-4 && value <= 1 + 1e-4);
const round3 = (value) => Math.round(value * 1000) / 1000;

/* Senkt die Sättigung, bis die Farbe in sRGB liegt. Helligkeit und Farbton bleiben.
   Das Ergebnis ist auf drei Stellen gerundet, also genau der Wert, der in tokens.css steht. */
export function fit([l, c, h, alpha]) {
	l = round3(l);
	let chroma = c;
	if (!inGamut([l, c, h])) {
		let low = 0;
		let high = c;
		for (let i = 0; i < 24; i++) {
			const mid = (low + high) / 2;
			if (inGamut([l, mid, h])) low = mid;
			else high = mid;
		}
		chroma = low;
	}
	const fitted = [l, Math.floor(chroma * 1000 + 1e-6) / 1000, h];
	return alpha == null ? fitted : [...fitted, alpha];
}

export function hex(color) {
	const encode = (value) => {
		const v = Math.min(1, Math.max(0, value));
		return v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055;
	};
	return `#${toLinear(fit(color))
		.map((value) => Math.round(encode(value) * 255).toString(16).padStart(2, '0'))
		.join('')}`;
}

function luminance(color) {
	const [r, g, b] = toLinear(fit(color)).map((value) => Math.min(1, Math.max(0, value)));
	return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/* WCAG-Kontrast zweier deckender Farben als [L, C, H]. */
export function contrast(a, b) {
	const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y);
	return (high + 0.05) / (low + 0.05);
}

// --- Die Palette -----------------------------------------------------------------------------

export function settings(config = {}) {
	const merged = {
		...DEFAULTS,
		...config,
		base: { ...DEFAULTS.base, ...config.base },
		accent: { ...DEFAULTS.accent, ...config.accent },
		series: { ...config.series },
		custom: { ...config.custom }
	};
	if (!MODES.includes(merged.default)) throw new Error(`fuge.json: "default" muss "light" oder "dark" sein, nicht "${merged.default}".`);
	for (const [name, hue] of Object.entries(merged.series)) {
		if (hue !== 'neutral' && typeof hue !== 'number') throw new Error(`fuge.json: series.${name} braucht einen Farbton in Grad oder "neutral".`);
	}
	for (const [name, entry] of Object.entries(merged.custom)) {
		for (const mode of MODES) {
			if (!Array.isArray(entry?.[mode]) || entry[mode].length < 3) throw new Error(`fuge.json: custom.${name}.${mode} braucht [L, C, H].`);
		}
	}
	return merged;
}

/* Alle Farben eines Schemas als { name: [L, C, H] oder [L, C, H, Deckkraft] }, noch nicht auf sRGB begrenzt. */
export function palette(mode, level, config = {}) {
	const { base, accent, series, custom } = settings(config);
	const dark = mode === 'dark';
	const k = level === 'high' ? 1 : 0;
	const pick = (light, darkValue) => (dark ? darkValue : light);
	const neutral = (l, extra = 0) => [l, base.chroma + extra, base.hue];
	/* Zustandsfarbe, als Schrift lesbar, und ihr weicher Hintergrund. */
	const state = (hue, light, lightChroma, darkValue) => [pick(light - 0.08 * k, darkValue + 0.06 * k), pick(lightChroma, 0.14), hue];
	const soft = (hue, lightChroma) => [pick(0.95, 0.3), pick(lightChroma, 0.05), hue];

	const tokens = {
		// Flächen: Abstufung über die Helligkeit, nicht über Rahmen.
		bg: neutral(pick(0.965 - 0.015 * k, 0.165 - 0.03 * k)),
		card: neutral(pick(1, 0.205 - 0.02 * k)),
		raised: neutral(pick(0.975, 0.245)),
		line: neutral(pick(0.905 - 0.1 * k, 0.29 + 0.12 * k)),
		'line-strong': neutral(pick(0.85 - 0.12 * k, 0.37 + 0.14 * k)),
		track: neutral(pick(0.915 - 0.05 * k, 0.31 + 0.06 * k)),
		// Liegt beim Antippen oder Überfahren über der Fläche.
		press: dark ? [1, 0, 0, 0.07] : [0.2, 0.01, base.hue, 0.07],
		scrim: dark ? [0, 0, 0, 0.68] : [0.2, 0.01, base.hue, 0.38],
		// Text in zwei Stufen. dim ist kein Textton, nur für Punkte und inaktive Balken.
		text: neutral(pick(0.2 - 0.06 * k, 0.96 + 0.03 * k)),
		muted: neutral(pick(0.47 - 0.12 * k, 0.74 + 0.12 * k), 0.008),
		dim: neutral(pick(0.71 - 0.08 * k, 0.51 + 0.08 * k), 0.006),
		// Gedrückter Zustand eines Knopfs in Textfarbe.
		'text-press': neutral(pick(0.33, 0.866), 0.006),
		accent: [pick(0.5 - 0.09 * k, 0.77 + 0.06 * k), pick(accent.chroma, 0.13), accent.hue],
		'on-accent': neutral(pick(1, 0.17)),
		'accent-soft': [pick(0.95, 0.29), pick(0.035, 0.055), accent.hue],
		ok: state(STATE_HUES.ok, 0.48, 0.13, 0.8),
		'ok-soft': soft(STATE_HUES.ok, 0.04),
		warn: state(STATE_HUES.warn, 0.5, 0.12, 0.8),
		'warn-soft': soft(STATE_HUES.warn, 0.05),
		// Punkt in Warnfarbe. warn ist für Schrift abgedunkelt und wirkt als Punkt im Hellen braun.
		'warn-dot': [pick(0.64, 0.8 + 0.06 * k), pick(0.16, 0.14), STATE_HUES.warn],
		bad: state(STATE_HUES.bad, 0.5, 0.17, 0.76),
		'bad-soft': soft(STATE_HUES.bad, 0.035)
	};
	// Datenreihen: eine Helligkeit für alle, damit kein Farbton lauter wirkt als ein anderer.
	for (const [name, hue] of Object.entries(series)) {
		tokens[name] = hue === 'neutral' ? neutral(pick(0.62, 0.66)) : [pick(0.56, 0.75), pick(0.15, 0.13), hue];
	}
	for (const [name, entry] of Object.entries(custom)) tokens[name] = entry[mode];
	return tokens;
}

const format = (color) => {
	const [l, c, h, alpha] = fit(color);
	return alpha == null ? `oklch(${l} ${c} ${h})` : `oklch(${l} ${c} ${h} / ${alpha})`;
};

/* Der Inhalt von tokens.css. Die Selektoren passen zu den Attributen, die der Schnipsel im Seitenkopf setzt. */
export function css(config = {}) {
	const { default: first } = settings(config);
	const second = first === 'dark' ? 'light' : 'dark';
	const block = (selector, mode, level) => {
		const colors = palette(mode, level, config);
		const lines = Object.entries(colors).map(([name, color]) => {
			const value = format(color);
			return color.length === 3 ? `\t--${name}: ${value}; /* ${hex(color)} */` : `\t--${name}: ${value};`;
		});
		// Flächen haben keinen Rahmen. --frame hält nur den Platz frei und wird bei hohem Kontrast sichtbar.
		lines.push(`\t--frame: ${level === 'high' ? 'var(--line)' : 'transparent'};`);
		const [l, c, h] = fit(colors.ok);
		lines.push(`\t--ok-glow: ${mode === 'dark' ? `0 0 8px oklch(${l} ${c} ${h} / 0.6)` : 'none'};`);
		// Der einzige Schatten: für Ebenen, die über dem Inhalt schweben. Im Dunkeln trägt ihn fast nur die Linie.
		const [near, far] = mode === 'dark' ? [0.3, 0.4] : [0.06, 0.1];
		lines.push(`\t--float: 0 2px 6px oklch(0 0 0 / ${near}), 0 8px 24px oklch(0 0 0 / ${far});`);
		// "only" verbietet einem WebView, das helle Schema bei dunklem Systemdesign selbst dunkel einzufärben.
		// Die erste Zeile gilt für Browser, die "only" nicht kennen.
		lines.push(mode === 'light' ? '\tcolor-scheme: light;\n\tcolor-scheme: only light;' : '\tcolor-scheme: dark;');
		return `${selector} {\n${lines.join('\n')}\n}`;
	};
	return [
		`/* Fuge ${VERSION} · tokens.css. Erzeugt von fuge.mjs aus fuge.json. Nicht von Hand ändern. */`,
		`:root {\n${Object.entries(STATIC_TOKENS)
			.map(([name, value]) => `\t--${name}: ${value};`)
			.join('\n')}\n}`,
		block(`:root,\n:root[data-theme='${first}']`, first, 'normal'),
		block(`:root[data-theme='${second}']`, second, 'normal'),
		block(`:root[data-contrast='high'],\n:root[data-theme='${first}'][data-contrast='high']`, first, 'high'),
		block(`:root[data-theme='${second}'][data-contrast='high']`, second, 'high')
	].join('\n\n') + '\n';
}

/* Der Schnipsel für den Seitenkopf. Er setzt Schema und Kontrast vor dem ersten Zeichnen und färbt die
   Leiste des Browsers. theme-color versteht nicht überall oklch(), deshalb stehen hier Hex-Werte. */
export function head(config = {}) {
	const [light, dark] = MODES.map((mode) => hex(palette(mode, 'normal', config).bg));
	const first = settings(config).default === 'dark' ? dark : light;
	return `<meta name="color-scheme" content="light dark">
<meta name="theme-color" content="${first}">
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
		document.querySelector('meta[name="theme-color"]').content = theme === 'dark' ? '${dark}' : '${light}';
	})();
</script>
`;
}

/* Prüft die Kontraste der Palette in allen vier Kombinationen. Liefert die Verstöße als Sätze. */
export function checkPalette(config = {}) {
	const { series, custom } = settings(config);
	const problems = [];
	for (const mode of MODES) {
		for (const level of LEVELS) {
			const p = palette(mode, level, config);
			const need = (front, back, minimum) => {
				const value = contrast(p[front], p[back]);
				if (value < minimum) problems.push(`${mode}/${level}: ${front} auf ${back} hat ${value.toFixed(2)}:1, nötig sind ${minimum}:1.`);
			};
			// Text braucht 4,5:1 (WCAG AA), bei hohem Kontrast 7:1 (AAA). Grafik braucht 3:1 (WCAG 1.4.11).
			const text = level === 'high' ? 7 : 4.5;
			for (const surface of ['bg', 'card', 'raised', 'accent-soft']) {
				need('text', surface, level === 'high' ? 12 : 10);
				need('muted', surface, text);
				need('accent', surface, text);
			}
			need('on-accent', 'accent', text);
			need('bg', 'text-press', text);
			for (const name of ['ok', 'warn', 'bad']) {
				for (const surface of ['bg', 'card', 'raised', `${name}-soft`]) need(name, surface, text);
			}
			for (const name of ['warn-dot', ...Object.keys(series)]) {
				for (const surface of ['bg', 'card', 'raised']) need(name, surface, 3);
			}
			for (const [name, entry] of Object.entries(custom)) {
				if (entry.contrast) need(name, 'card', entry.contrast);
			}
			// Flächen müssen sich ohne Rahmen unterscheiden lassen.
			if (contrast(p.card, p.bg) <= 1.07) problems.push(`${mode}/${level}: card hebt sich nicht von bg ab.`);
			if (contrast(p.line, p.card) <= (level === 'high' ? 1.6 : 1.2)) problems.push(`${mode}/${level}: line ist auf card zu schwach.`);
		}
	}
	return problems;
}

// --- Regeln im Code --------------------------------------------------------------------------

const HTML_LIKE = new Set(['.html', '.svelte', '.vue', '.astro']);
const SCANNED = new Set(['.css', ...HTML_LIKE]);
const SCRIPTS = new Set(['.js', '.mjs', '.ts']);
const SKIPPED_DIRS = new Set(['node_modules', '.git', '.svelte-kit', 'dist', 'build', 'fonts']);

const FIXED_COLOR = /#[0-9a-fA-F]{3,8}\b|(?<![\w-])(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(|(?<![\w-])(?:white|black|red|green|blue|gray|grey|orange|yellow|purple|pink)(?![\w-])/;
const RADII = new Set(['0', '2px', '4px', '6px', '8px', '12px', '16px', '999px', '50%', 'inherit']);
const WEIGHTS = new Set(['400', '500', '600', 'normal', 'inherit']);
const ICON_STROKE = '1.75';
const RING = /^(?:inset\s+)?0\s+0\s+0\s+\d+px\s+var\(--[\w-]+\)$/;

/* Ersetzt Treffer durch Leerzeichen und lässt Zeilenumbrüche stehen, damit Zeilennummern stimmen. */
const blank = (text, pattern) => text.replace(pattern, (match) => match.replace(/[^\n]/g, ' '));

function checkDeclaration(property, value) {
	const problems = [];
	if (property === 'color-scheme') problems.push('color-scheme steht nur in tokens.css.');
	if (FIXED_COLOR.test(value)) problems.push(`Feste Farbe in „${property}: ${value}“. Farben kommen als var(--…) aus tokens.css.`);
	if (property === 'font-size' || property === 'font') {
		const size = /(\d*\.?\d+)px/.exec(value);
		if (size && (Number(size[1]) < 12 || !Number.isInteger(Number(size[1])))) {
			problems.push(`Schriftgröße ${size[1]}px. Erlaubt sind ganze Pixel ab 12.`);
		}
	}
	// Zwei Zahlen sind der Gewichtsbereich einer variablen Schrift in @font-face.
	if (property === 'font-weight' && !/^\d+\s+\d+$/.test(value) && !value.startsWith('var(') && !WEIGHTS.has(value)) {
		problems.push(`Schriftgewicht ${value}. Erlaubt sind 400, 500 und 600.`);
	}
	if (/^border(-\w+){0,2}-radius$/.test(property) && !/calc\(|min\(|max\(/.test(value)) {
		const wrong = value.split(/[\s/]+/).filter((part) => !part.startsWith('var(') && !RADII.has(part));
		if (wrong.length) problems.push(`Radius ${wrong.join(' ')}. Erlaubt sind var(--r-…), 2px und 4px für Balken, 50% für Kreise.`);
	}
	if (property === 'box-shadow' && !['none', 'inherit'].includes(value)) {
		const parts = value.split(/,(?![^(]*\))/).map((part) => part.trim());
		if (!parts.every((part) => /^var\(--[\w-]+\)$/.test(part) || RING.test(part))) {
			problems.push(`Schatten „${value}“. Fuge kennt keine Schatten, nur Ringe wie „0 0 0 1px var(--line)“.`);
		}
	}
	return problems;
}

/* Prüft den Text einer CSS-, HTML- oder Komponentendatei. Liefert [{ line, message }].
   Eine Zeile mit dem Kommentar fuge-ignore ist ausgenommen. */
export function scan(text, extension = '.css') {
	const ignored = new Set();
	text.split('\n').forEach((line, index) => line.includes('fuge-ignore') && ignored.add(index + 1));
	const findings = [];
	const lineAt = (offset) => text.slice(0, offset).split('\n').length;
	const report = (offset, messages) => {
		const line = lineAt(offset);
		if (!ignored.has(line)) for (const message of messages) findings.push({ line, message });
	};
	const declarations = (css, offset) => {
		const clean = blank(blank(css, /\/\*[\s\S]*?\*\//g), /url\([^)]*\)/g);
		for (const match of clean.matchAll(/([\w-]+)\s*:\s*([^;{}]+)(?=[;}])/g)) {
			report(offset + match.index, checkDeclaration(match[1].toLowerCase(), match[2].trim().replace(/\s*!important$/, '')));
		}
	};
	if (!HTML_LIKE.has(extension)) {
		declarations(text, 0);
		return findings;
	}
	let markup = blank(text, /<!--[\s\S]*?-->/g);
	for (const match of markup.matchAll(/<style\b[^>]*>([\s\S]*?)<\/style>/g)) {
		declarations(match[1], match.index + match[0].indexOf(match[1]));
	}
	markup = blank(blank(markup, /<style\b[^>]*>[\s\S]*?<\/style>/g), /<script\b[^>]*>[\s\S]*?<\/script>/g);
	for (const match of markup.matchAll(/\sstyle\s*=\s*"([^"]*)"/g)) declarations(`${match[1]};`, match.index);
	for (const match of markup.matchAll(/\s(fill|stroke|stop-color|flood-color|color|bgcolor)\s*=\s*"([^"]*)"/g)) {
		if (FIXED_COLOR.test(match[2])) report(match.index, [`Feste Farbe in ${match[1]}="${match[2]}". Nimm currentColor oder var(--…).`]);
	}
	// Icons erkennt die Prüfung am Zeichenfeld von 24 Einheiten.
	for (const match of markup.matchAll(/<svg\b[^>]*viewBox="0 0 24 24"[^>]*>/g)) {
		const stroke = /\sstroke-width="([^"]*)"/.exec(match[0])?.[1];
		if (stroke && stroke !== ICON_STROKE) report(match.index, [`Icon mit Strichstärke ${stroke}. Icons kommen aus Lucide mit ${ICON_STROKE}, siehe DESIGN.md.`]);
	}
	return findings;
}

/* Namen aller Variablen, die ein Text setzt: als Deklaration, als style:--name einer Komponente
   oder als Zeichenkette in einem Skript, das sie per setProperty setzen könnte. */
export function definedVariables(text) {
	const names = new Set();
	for (const match of text.matchAll(/(?<![\w-])--([a-zA-Z][\w-]*)\s*:|style:--([a-zA-Z][\w-]*)|['"`]--([a-zA-Z][\w-]*)['"`]/g)) {
		names.add(match[1] ?? match[2] ?? match[3]);
	}
	return names;
}

/* Sucht var(--name) ohne Ersatzwert, dessen Name weder in tokens.css noch im Projekt gesetzt wird.
   Ein Tippfehler oder ein alter Name bliebe sonst unbemerkt: Der Browser nimmt dann stillschweigend nichts. */
export function unknownVariables(text, known) {
	const ignored = new Set();
	text.split('\n').forEach((line, index) => line.includes('fuge-ignore') && ignored.add(index + 1));
	const clean = blank(blank(text, /\/\*[\s\S]*?\*\//g), /<!--[\s\S]*?-->/g);
	const findings = [];
	for (const match of clean.matchAll(/var\(\s*--([a-zA-Z][\w-]*)\s*\)/g)) {
		const line = clean.slice(0, match.index).split('\n').length;
		if (!known.has(match[1]) && !ignored.has(line)) {
			findings.push({ line, message: `Unbekannte Variable --${match[1]}. tokens.css kennt sie nicht, und im Projekt setzt sie niemand.` });
		}
	}
	return findings;
}

function filesUnder(path, extensions = SCANNED) {
	if (!existsSync(path)) throw new Error(`${path} gibt es nicht.`);
	if (statSync(path).isFile()) return extensions.has(extname(path)) ? [path] : [];
	return readdirSync(path, { withFileTypes: true }).flatMap((entry) => {
		if (entry.isDirectory()) return SKIPPED_DIRS.has(entry.name) ? [] : filesUnder(join(path, entry.name), extensions);
		return extensions.has(extname(entry.name)) ? [join(path, entry.name)] : [];
	});
}

// --- Befehle ---------------------------------------------------------------------------------

function load(args) {
	const flag = args.indexOf('--config');
	const path = resolve(flag >= 0 ? args[flag + 1] : 'fuge.json');
	if (!existsSync(path)) return { root: dirname(path), config: null, path };
	return { root: dirname(path), config: JSON.parse(readFileSync(path, 'utf8')), path };
}

const tokensPath = (root, config) => resolve(root, config.assets, 'tokens.css');

function requireConfig(project) {
	if (!project.config) throw new Error(`${project.path} fehlt. Ein Projekt richtet „fuge.mjs init“ aus dem Fuge-Repository ein.`);
	if (!project.config.assets) throw new Error('fuge.json: "assets" fehlt, der Ordner mit tokens.css.');
	return project;
}

function tokensCommand(args) {
	const { root, config } = requireConfig(load(args));
	const path = tokensPath(root, config);
	const next = css(config);
	const current = existsSync(path) ? readFileSync(path, 'utf8') : '';
	if (current === next) return 0;
	if (args.includes('--check')) {
		console.error(`${relative(process.cwd(), path)} ist veraltet: node fuge.mjs tokens`);
		return 1;
	}
	mkdirSync(dirname(path), { recursive: true });
	writeFileSync(path, next);
	console.log(`${relative(process.cwd(), path)} aktualisiert`);
	return 0;
}

function checkCommand(args) {
	const { root, config } = requireConfig(load(args));
	const tokens = tokensPath(root, config);
	const problems = checkPalette(config).map((problem) => `fuge.json: ${problem}`);
	if (!existsSync(tokens) || readFileSync(tokens, 'utf8') !== css(config)) {
		problems.push(`${relative(process.cwd(), tokens)} ist veraltet: node fuge.mjs tokens`);
	}
	const given = args.filter((arg, index) => !arg.startsWith('--') && args[index - 1] !== '--config');
	const targets = given.length ? given.map((path) => resolve(path)) : (config.check ?? [config.assets]).map((path) => resolve(root, path));
	const files = [...new Set(targets.flatMap((path) => filesUnder(path)))].filter((file) => file !== tokens);
	const texts = new Map(files.map((file) => [file, readFileSync(file, 'utf8')]));
	// Bekannt ist, was tokens.css, die Kopien im Assets-Ordner oder das Projekt selbst setzen.
	const known = definedVariables(css(config));
	const sources = [...targets, resolve(root, config.assets)].flatMap((path) => filesUnder(path, new Set([...SCANNED, ...SCRIPTS])));
	for (const file of new Set(sources)) {
		for (const name of definedVariables(texts.get(file) ?? readFileSync(file, 'utf8'))) known.add(name);
	}
	for (const [file, text] of texts) {
		for (const { line, message } of [...scan(text, extname(file)), ...unknownVariables(text, known)]) {
			problems.push(`${relative(process.cwd(), file)}:${line}  ${message}`);
		}
	}
	if (problems.length) {
		console.error(problems.join('\n'));
		console.error(`\nFuge: ${problems.length} ${problems.length === 1 ? 'Verstoß' : 'Verstöße'}.`);
		return 1;
	}
	console.log(`Fuge: keine Verstöße in ${files.length} Dateien.`);
	return 0;
}

function initCommand(args) {
	const source = dirname(fileURLToPath(import.meta.url));
	if (!existsSync(join(source, 'css', 'base.css'))) throw new Error('init läuft nur aus dem Fuge-Repository, nicht aus der Kopie eines Projekts.');
	const option = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
	const project = load(args);
	const config = project.config ?? {};
	const before = JSON.stringify(project.config);
	config.assets = option('--assets') ?? config.assets;
	config.profile = option('--profile') ?? config.profile;
	config.tools = option('--tools') ?? config.tools ?? 'fuge';
	if (!config.assets) throw new Error('Wohin mit den CSS-Dateien? --assets <ordner>, etwa web/fuge.');
	if (!['kiosk', 'app'].includes(config.profile)) throw new Error('Welches Profil? --profile kiosk oder --profile app.');
	if (!project.config) {
		config.check = [config.assets];
		config.default = config.profile === 'kiosk' ? 'dark' : 'light';
		config.accent = { hue: DEFAULTS.accent.hue };
		config.series = {};
	}
	const assets = resolve(project.root, config.assets);
	const tools = resolve(project.root, config.tools);
	mkdirSync(join(assets, 'fonts'), { recursive: true });
	mkdirSync(tools, { recursive: true });
	for (const name of ['base.css', `${config.profile}.css`, 'fonts.css']) copyFileSync(join(source, 'css', name), join(assets, name));
	for (const name of readdirSync(join(source, 'css', 'fonts'))) copyFileSync(join(source, 'css', 'fonts', name), join(assets, 'fonts', name));
	copyFileSync(join(source, 'theme.js'), join(assets, 'theme.js'));
	for (const name of ['fuge.mjs', 'DESIGN.md']) copyFileSync(join(source, name), join(tools, name));
	// Eine vorhandene fuge.json bleibt Zeichen für Zeichen stehen, solange sich an ihren Werten nichts ändert.
	if (JSON.stringify(config) !== before) writeFileSync(project.path, `${JSON.stringify(config, null, '\t')}\n`);
	writeFileSync(join(assets, 'tokens.css'), css(config));
	console.log(`Fuge ${VERSION} liegt in ${relative(process.cwd(), assets) || '.'} (CSS, Schrift, theme.js) und ${relative(process.cwd(), tools) || '.'} (fuge.mjs, DESIGN.md).`);
	return 0;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
	const [command, ...args] = process.argv.slice(2);
	const headCommand = (rest) => {
		process.stdout.write(head(load(rest).config ?? {}));
		return 0;
	};
	const commands = { tokens: tokensCommand, check: checkCommand, head: headCommand, init: initCommand };
	try {
		if (!commands[command]) throw new Error('Aufruf: node fuge.mjs tokens [--check] | check [pfade…] | head | init --assets <ordner> --profile kiosk|app');
		process.exit(commands[command](args));
	} catch (error) {
		console.error(error.message);
		process.exit(2);
	}
}
