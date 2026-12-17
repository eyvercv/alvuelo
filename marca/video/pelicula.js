// Película de Alvuelo. Cada escena es una función de su tiempo local; CLIP ('a'|'b'|'c') saca solo una, para los bucles.
const AP = 'M4 46L38 46C38 64.778 22.778 80 4 80Z', AG = 'M42 16L96 16C96 45.823 71.823 70 42 70Z'; // ala pequeña y ala grande del símbolo
const T = {
  es: { lema: 'Hablas y ya\nestá escrito.', voz: ['El', 'jueves', 'llevo', 'los', 'planos', 'a', 'las', 'diez.', '¿Comemos', 'juntos?'], para: 'Mensaje', ya: 'Suelta la tecla. *Ya* *está.*',
    num: '0,3 s', numP: 'desde que sueltas la tecla\nhasta que tienes el texto.', nota: 'Medido con 11 s de voz en un portátil con Intel Core i5-1035G1, sin tarjeta gráfica dedicada.',
    local: 'Se queda\nen tu *equipo.*', localP: 'Sin cuenta. Sin nube. Sin cuota.', fin: 'Gratis para Windows', url: 'eyver.my/alvuelo' },
  en: { lema: 'You speak and it’s\nalready written.', voz: ['I’ll', 'bring', 'the', 'plans', 'on', 'Thursday', 'at', 'ten.', 'Lunch', 'together?'], para: 'Message', ya: 'Let go of the key. *Done.*',
    num: '0.3 s', numP: 'from letting go of the key\nto having the text.', nota: 'Measured with 11 s of speech on a laptop with an Intel Core i5-1035G1 and no dedicated graphics card.',
    local: 'It stays on\nyour *computer.*', localP: 'No account. No cloud. No fee.', fin: 'Free for Windows', url: 'eyver.my/alvuelo' },
  zh: { lema: '话音刚落，\n文字已成。', voz: ['我', '周四', '十点', '带', '图纸', '过去，', '中午', '一起', '吃饭', '吗？'], para: '消息', ya: '松开按键， *已经写好。*',
    num: '0.3 秒', numP: '从松开按键\n到拿到文字。', nota: '在搭载 Intel Core i5-1035G1、无独立显卡的笔记本上，以 11 秒语音测得。',
    local: '一切留在\n*你的电脑。*', localP: '无需账号，无需云端，没有订阅费。', fin: 'Windows 免费使用', url: 'eyver.my/alvuelo' },
}[LANG];
const unir = LANG === 'zh' ? '' : ' ';
const alas = (c1, c2) => `<svg viewBox="0 12 100 72"><path class="ap" d="${AP}" fill="${c1}"/><path class="ag" d="${AG}" fill="${c2}"/></svg>`;
document.body.insertAdjacentHTML('beforeend', `
<section id="lema" style="background:#bf2508;color:#fff"><div class="alas" id="a1">${alas('#fff', '#fff')}</div><h1 id="lemaT">${partir(T.lema)}</h1></section>
<section id="dicta" style="background:#fcfaf9"><div id="hoja"><small>${T.para}</small><p id="escrito"></p></div>
  <div id="tarjeta"><p id="oido"></p><div id="fila"><i id="punto"></i><span id="barras">${'<b></b>'.repeat(9)}</span><em id="reloj"></em><svg viewBox="0 0 10 10"><path d="M1 1L9 9M9 1L1 9"/></svg></div></div>
  <h2 id="ya">${partir(T.ya)}</h2></section>
<section id="num" style="background:#4a0f2a;color:#fff"><h1 id="cifra">${T.num}</h1><h2 id="numP">${partir(T.numP)}</h2><p id="nota">${T.nota}</p></section>
<section id="app" style="background:#f5f2f2"><h1 id="localT">${partir(T.local)}</h1><p id="localP">${T.localP}</p><div id="pila"><img src="cap/historial-${LANG}.png"><img src="cap/modelos-${LANG}.png"><img src="cap/general-${LANG}.png"></div></section>
<section id="fin" style="background:#bf2508;color:#fff"><div class="alas" id="a2">${alas('#fff', '#fff')}</div><h1 id="nombre"><span>alvuelo</span></h1><h2 id="finT">${T.fin}</h2><p id="url">${T.url}</p></section>`);

// Las dos alas llegan batiendo: giran sobre la esquina donde se tocan y se asientan sin rebote.
const bate = (id, lt, ini) => ['.ap', '.ag'].forEach((s, i) => {
  const k = expo(P(lt, ini + i * .09, 1.1)), g = (1 - k) * (i ? -70 : 60);
  $(`${id} ${s}`).style.cssText = `transform-origin:40px 46px;transform:translate(${(1 - k) * (i ? 50 : -40)}px,${(1 - k) * 46}px) rotate(${g}deg) scale(${.3 + .7 * k});opacity:${P(lt, ini + i * .09, .18)}`;
});
// Una escena entra como un círculo que crece desde (x, y) sobre la anterior.
const abre = (id, lt, x, y) => pon(id, { display: 'block', clipPath: lt < .75 ? `circle(${mueve(P(lt, 0, .75)) * 2300}px at ${x}px ${y}px)` : 'none' });

const VOZ = .95, PASO = .3, SUELTA = VOZ + PASO * T.voz.length + .15; // primera palabra, ritmo y momento en que se suelta la tecla
const escenas = {
  lema(lt) {
    pon('#a1', { transform: `scale(${1 + lt * .012})` }); bate('#a1', lt, .1); palabras('#lemaT', lt, .55, .075, .9);
  },
  dicta(lt) {
    const abierta = mueve(P(lt, VOZ - .25, .45)), cierra = mueve(P(lt, SUELTA + .12, .4)), k = sale(P(lt, .25, .6));
    const n = Math.floor(clamp((lt - VOZ) / PASO + 1, 0, T.voz.length)), firme = Math.max(0, n - 2);
    const ancho = lerp(lerp(184, 394, abierta), 184, cierra), alto = lerp(lerp(40, 92, abierta), 40, cierra);
    pon('#tarjeta', { width: `${ancho}px`, height: `${alto}px`, opacity: k * (1 - P(lt, SUELTA + .5, .25)), transform: `translate(-50%,${(1 - k) * 30}px) scale(2.5)` });
    $('#oido').innerHTML = `<span>${T.voz.slice(0, firme).join(unir)}</span>${unir}${T.voz.slice(firme, n).join(unir)}<u></u>`;
    pon('#oido', { opacity: abierta * (1 - cierra) });
    const habla = P(lt, VOZ - .2, .25) * (1 - P(lt, SUELTA - .2, .2));
    $$('#barras b').forEach((b, i) => pon(b, { height: `${3.5 + habla * 12 * Math.abs(Math.sin(i * .9 + lt * 7.3) * Math.cos(i * .37 - lt * 4.1))}px` }));
    $('#reloj').textContent = `0:0${Math.floor(clamp(lt - .4, 0, 9))}`; pon('#reloj', { opacity: abierta * (1 - cierra) });
    pon('#punto', { opacity: .55 + .45 * Math.cos(lt * 5) });
    const e = lt > SUELTA + .3; // el texto cae entero: es lo que tarda de verdad
    $('#escrito').innerHTML = `${e ? T.voz.join(unir) : ''}<u style="opacity:${Math.floor(lt / .53) % 2 ? 0 : 1}"></u>`;
    const c = sale(P(lt, SUELTA + .3, .5)), s = sale(P(lt, 0, .8));
    pon('#hoja', { transform: `translate(-50%,${(1 - s) * 60 + 90 * mueve(P(lt, SUELTA + .35, .8))}px) scale(${1 + .015 * Math.sin(c * Math.PI)})`, opacity: s });
    pon('#escrito', { color: `color-mix(in srgb,#bf2508 ${(1 - P(lt, SUELTA + .5, .7)) * 100}%,#251815)` });
    palabras('#ya', lt, SUELTA + .72, .07, .8);
  },
  num(lt) {
    const k = expo(P(lt, .3, 1)); pon('#cifra', { opacity: P(lt, .3, .2), transform: `translateY(${(1 - k) * 180}px) scale(${1 + lt * .008})` });
    palabras('#numP', lt, .65, .05, .8); aparece('#nota', lt, 1.3);
  },
  app(lt) {
    palabras('#localT', lt, .35, .08, .9); aparece('#localP', lt, 1);
    $$('#pila img').forEach((im, i) => { // la de delante se va a la izquierda y deja ver la siguiente
      const j = 2 - i, s = expo(P(lt, .25 + j * .08, 1.1)), q = j < 2 ? mueve(P(lt, 2 + j * 1.35, .8)) : 0, d = j - mueve(P(lt, 2, .8)) - mueve(P(lt, 3.35, .8)), z = Math.max(0, d);
      pon(im, { opacity: 1 - P(q, .8, .2), transform: `translate(${(1 - s) * 900 + z * 58}px,${q * 760 + z * -34}px) rotate(${q * -5}deg) scale(${1 - z * .05})` });
    });
  },
  fin(lt) {
    bate('#a2', lt, .15); const k = expo(P(lt, .55, .9)); pon('#nombre span', { transform: `translateY(${(1 - k) * 110}%)` });
    aparece('#finT', lt, 1); aparece('#url', lt, 1.25);
  },
};
// [escena, empieza, desde dónde se abre]. Cada una tapa a la anterior.
const N = SUELTA + 2.1, GUION = [['lema', 0], ['dicta', 2.5, 960, 830], ['num', 2.5 + N, 960, 420], ['app', 6.2 + N, 300, 540], ['fin', 12.1 + N, 1350, 540]];
const SOLO = { a: ['dicta', N], b: ['app', 5.6], c: ['fin', 3.6] }[window.CLIP];
window.DUR = SOLO ? SOLO[1] : 15.9 + N;
window.render = (t) => {
  $$('section').forEach((s) => { s.style.display = 'none'; });
  if (SOLO) { pon('#' + SOLO[0], { display: 'block', clipPath: 'none' }); return escenas[SOLO[0]](t + (window.CLIP === 'a' ? 0 : .12)); }
  GUION.forEach(([id, ini, x, y], i) => {
    const lt = t - ini, sig = GUION[i + 1]?.[1] ?? 1e9;
    if (lt < 0 || t > sig + .8) return;
    i ? abre('#' + id, lt, x, y) : pon('#' + id, { display: 'block' });
    escenas[id](lt);
  });
};
window.listo = Promise.all([document.fonts.ready, ...['800 90px Titular', '400 30px Texto', '700 30px Texto'].map((f) => document.fonts.load(f)), ...[...document.images].map((i) => i.decode())]);
