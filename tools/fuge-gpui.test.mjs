/* Tests the search for fixed colors and the color conversion in tools/fuge-gpui.mjs.
   Run: node --test tools/fuge-gpui.test.mjs */
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fixedColorLines, fixedColors, floatShadow, parseShadows, srgb } from './fuge-gpui.mjs';

// Each line builds a fixed color in its own way.
const fixed = [
	'let c = rgb(0xff0000);',
	'let c = gpui::rgb(0xff0000);',
	'let c = rgba(0xff000080);',
	'let c = rgb (0x11_22_33);',
	'let c = hsla(0.5, 0.5, 0.5, 1.0);',
	'let c = gpui::hsla(0., 0., 0., 0.5);',
	'let c = opaque_grey(0.5, 1.0);',
	'let c = gpui::black();',
	'let c = white();',
	'let c = gpui::red();',
	'let c = Hsla::black();',
	'let c = 0x2d2a2e;',
	'const BG: u32 = 0xF8EFE7FF;',
	'let c = Rgba { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };',
	'let c = gpui::Rgba { r: 1., g: 0.5, b: 0.25, a: 1.0 };',
	'let c = Some(Hsla{h:0.0,s:0.0,l:0.0,a:1.0});',
	'let c = Hsla { h: 0.5, s: 1.0 / 2.0, l: 0.5, a: p.text.a };',
	'let c = Hsla { l: 0.2, ..p.text };',
	'let c = Rgba { g: -0.5e-1_f32, ..p.text };',
	'fn f<\'a>(s: &\'a str) -> Hsla { rgb(0x123456).into() }',
	'let q = \'"\'; let c = rgb(0x123456);',
	"let q = '\\''; let c = white();",
	'let s = r#"ein "Zitat""#; let c = black();',
	'let c = rgb(0x123456); // transparent_black() would be right',
];

// No line builds a fixed color.
const free = [
	'let c = Hsla::transparent_black();',
	'let c = gpui::transparent_black();',
	'let c = p.text.opacity(0.5);',
	'let c = p.text.alpha(0.5);',
	'let c = p.press.blend(p.card);',
	'let c = Hsla { h: a.h, s: a.s, l: mix(a.l, b.l), a: b.a };',
	'let c = Hsla { a: 0.5, ..p.bg };',
	'let c = Rgba { r, g, b, a: 1.0 };',
	'let c = p.text.to_rgb();',
	'let x = c.rgb();',
	'let n = 0x1F;',
	'let n = 0xdead_beef_u64;',
	'let n = 0xFFFF;',
	'pub fn rgb(r: u8) -> u32 {',
	'fn white() -> Hsla {',
	'/// Example: rgb(0xff0000)',
	'//! white() is forbidden.',
	'// Rgba { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }',
	'/* rgb(0xff0000) */',
	'let x = 1; // 0xff0000 would be wrong',
	'let s = "rgb(0xff0000)";',
	'let s = r#"white()"#;',
	'let s = b"0xff0000";',
	'let c = rgb(0x123456); // fuge-ignore: logo, same in both schemes',
	'let theme = theme_for(dark);',
	'let color = white_balance(x);',
	'let l = srgb_decode(x);',
];

for (const code of fixed) {
	test(`fixed color: ${code}`, () => assert.deepEqual(fixedColorLines(code), [1]));
}
for (const code of free) {
	test(`no fixed color: ${code}`, () => assert.deepEqual(fixedColorLines(code), []));
}

test('struct literal over several lines', () => {
	const source = 'fn red() -> Rgba {\n    Rgba {\n        r: 1.0,\n        g: 0.0,\n        b: 0.0,\n        a: 1.0,\n    }\n}\n';
	assert.deepEqual(fixedColorLines(source), [2]);
});

test('function that returns a palette color', () => {
	assert.deepEqual(fixedColorLines('fn ink(p: &Palette) -> Hsla {\n    p.text\n}\n'), []);
});

test('block comment over several lines, also nested', () => {
	const source = '/* outer\n   /* inner */\n   white()\n*/\nlet c = black();\n';
	assert.deepEqual(fixedColorLines(source), [5]);
});

test('string over several lines', () => {
	const source = 'let s = "first line\nrgb(0x123456)\n";\nlet c = white();\n';
	assert.deepEqual(fixedColorLines(source), [4]);
});

test('only tokens.rs is exempt', () => {
	const base = mkdtempSync(join(tmpdir(), 'fuge-gpui-'));
	const files = {
		'src/fuge/tokens.rs': 'fn f() -> Hsla { rgb(0x123456).into() }\n',
		'src/fuge/ui.rs': 'let c = white();\n',
		'src/ui.rs': 'let c = Rgba { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };\n',
		'examples/demo.rs': '\nlet c = hsla(0., 0., 0., 1.);\n',
		'target/debug/build/x.rs': 'let c = white();\n',
	};
	try {
		for (const [path, source] of Object.entries(files)) {
			mkdirSync(dirname(join(base, path)), { recursive: true });
			writeFileSync(join(base, path), source);
		}
		assert.deepEqual(fixedColors(base).sort(), [
			'examples/demo.rs:2: fixed color',
			'src/fuge/ui.rs:1: fixed color',
			'src/ui.rs:1: fixed color',
		]);
	} finally {
		rmSync(base, { recursive: true, force: true });
	}
});

test('OKLCH converts to sRGB', () => {
	assert.deepEqual(srgb([1, 0, 264]), [1, 1, 1, 1]);
	assert.deepEqual(srgb([0, 0, 264]), [0, 0, 0, 1]);
	// Pure sRGB red is oklch(0.628 0.2577 29.23), already at the edge of the gamut.
	const [r, g, b] = srgb([0.628, 0.2577, 29.23]);
	assert.ok(r > 0.99 && g < 0.02 && b < 0.02, `${r} ${g} ${b}`);
	assert.equal(srgb([0.2, 0.01, 264, 0.07])[3], 0.07);
});

test('a color outside sRGB is limited to the gamut', () => {
	for (const channel of srgb([0.7, 0.4, 150])) assert.ok(channel >= 0 && channel <= 1);
});

test('--float comes from tokens.css of fuge.mjs for each scheme', () => {
	const config = JSON.parse(readFileSync(new URL('../fuge.json', import.meta.url), 'utf8'));
	for (const level of ['normal', 'high']) {
		assert.equal(floatShadow('light', level, config), '0 2px 6px oklch(0 0 0 / 0.06), 0 8px 24px oklch(0 0 0 / 0.1)');
		assert.equal(floatShadow('dark', level, config), '0 2px 6px oklch(0 0 0 / 0.3), 0 8px 24px oklch(0 0 0 / 0.4)');
	}
});

test('shadows are split into layers', () => {
	assert.deepEqual(parseShadows('0 2px 6px oklch(0 0 0 / 0.06), 0 8px 24px oklch(0 0 0 / 0.1)'), [
		{ x: 0, y: 2, blur: 6, spread: 0, color: [0, 0, 0, 0.06] },
		{ x: 0, y: 8, blur: 24, spread: 0, color: [0, 0, 0, 0.1] },
	]);
	assert.deepEqual(parseShadows('1px -2px 3px 4px oklch(0.5 0.1 30)'), [{ x: 1, y: -2, blur: 3, spread: 4, color: [0.5, 0.1, 30] }]);
	assert.throws(() => parseShadows('0 0 8px red'), /Cannot read/);
});

test('tokens.rs carries --float as two layers per scheme', () => {
	const source = readFileSync(new URL('../src/fuge/tokens.rs', import.meta.url), 'utf8');
	assert.match(source, /pub float: \[BoxShadow; 2\],/);
	const near = (alpha) => `shadow(0.0, 2.0, 6.0, 0.0, c(0.0, 0.0, 0.0, ${alpha})),`;
	const far = (alpha) => `shadow(0.0, 8.0, 24.0, 0.0, c(0.0, 0.0, 0.0, ${alpha})),`;
	assert.equal(source.split(near('0.06')).length - 1, 2, 'light, normal and high contrast');
	assert.equal(source.split(far('0.1')).length - 1, 2);
	assert.equal(source.split(near('0.3')).length - 1, 2, 'dark, normal and high contrast');
	assert.equal(source.split(far('0.4')).length - 1, 2);
});
