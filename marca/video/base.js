// Piezas de animación por tiempo. Todo depende solo de t: el mismo t da siempre el mismo cuadro.
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const LANG = new URLSearchParams(location.search).get('lang') || 'es';

const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
const lerp = (a, b, k) => a + (b - a) * k;
const P = (t, inicio, dur) => clamp((t - inicio) / dur);            // progreso lineal 0..1
const sale = (x) => 1 - (1 - x) ** 4;                                // ease-out: lo que entra
const expo = (x) => (x >= 1 ? 1 : 1 - 2 ** (-10 * x));               // ease-out largo: títulos
const mueve = (x) => (x < .5 ? 4 * x ** 3 : 1 - (-2 * x + 2) ** 3 / 2); // ease-in-out: cámara, cursor
const entra = (x) => x ** 3;                                         // ease-in: lo que se va
// Curva como la de CSS: curva(.4, 0, .1, 1)(x). Para copiar la de una referencia.
const curva = (x1, y1, x2, y2) => (x) => {
  if (x <= 0 || x >= 1) return clamp(x);
  const b = (a, c, u) => 3 * a * u * (1 - u) ** 2 + 3 * c * u * u * (1 - u) + u ** 3;
  let a = 0, z = 1;
  for (let i = 0; i < 24; i++) { const m = (a + z) / 2; b(x1, x2, m) < x ? (a = m) : (z = m); }
  return b(y1, y2, a);
};
const azar = (s) => () => { s = (s * 16807) % 2147483647; return s / 2147483647; }; // con semilla

// Escena visible entre a y b. Devuelve el tiempo local, o null si no toca.
// salida: 'funde' | 'desenfoca' | 'corta'
function escena(sel, t, a, b, { fi = .5, fo = .4, salida = 'funde' } = {}) {
  const el = $(sel);
  if (t < a || t >= b) { el.style.display = 'none'; return null; }
  const s = salida === 'corta' ? 0 : entra(P(t, b - fo, fo));
  el.style.display = 'block';
  el.style.opacity = P(t, a, fi) * (1 - s);
  el.style.filter = salida === 'desenfoca' && s ? `blur(${s * 18}px)` : 'none';
  return t - a;
}

// Titular que sube palabra a palabra desde una máscara. Marca el acento con *asteriscos*.
const partir = (texto) => texto.split('\n').map((l) => l.split(' ').map((p) => {
  const acento = p.startsWith('*');
  return `<span class="pal"><i${acento ? ' class="acento"' : ''}>${p.replaceAll('*', '')}</i></span>`;
}).join(' ')).join('<br>');
function palabras(sel, lt, inicio, paso = .07, dur = .9) {
  $$(sel + ' .pal > i').forEach((i, n) => { i.style.transform = `translateY(${(1 - expo(P(lt, inicio + n * paso, dur))) * 115}%)`; });
}

function aparece(sel, lt, inicio, { dur = .7, y = 24, blur = 0, hasta = Infinity } = {}) {
  const k = sale(P(lt, inicio, dur));
  for (const el of $$(sel)) {
    el.style.opacity = k * (1 - P(lt, hasta, .35));
    el.style.transform = `translateY(${(1 - k) * y}px)`;
    if (blur) el.style.filter = `blur(${(1 - k) * blur}px)`;
  }
}

// Trazo SVG que se dibuja. El path lleva pathLength="1".
function traza(sel, k) {
  for (const el of $$(sel)) { el.style.strokeDasharray = '1 1'; el.style.strokeDashoffset = 1 - k; el.style.opacity = k > .001 ? 1 : 0; }
}

// Cámara sobre una captura. Claves: [[t, escala, focoX 0..1, focoY 0..1], …]
// El foco se lleva al centro del marco sin dejar ver el borde.
function camara(sel, lt, claves) {
  const el = $(sel);
  const i = Math.max(0, claves.findLastIndex((c) => lt >= c[0]));
  const A = claves[i];
  const B = claves[i + 1] || A;
  const k = A === B ? 1 : mueve(P(lt, A[0], B[0] - A[0]));
  const [s, fx, fy] = [1, 2, 3].map((j) => lerp(A[j], B[j], k));
  const marco = el.parentElement;
  const pos = (f, largo, caja) => clamp(caja / 2 - f * largo * s, Math.min(0, caja - largo * s), 0);
  el.style.transformOrigin = '0 0';
  el.style.transform = `translate(${pos(fx, el.offsetWidth, marco.clientWidth)}px, ${pos(fy, el.offsetHeight, marco.clientHeight)}px) scale(${s})`;
}

// Cursor: va de un punto a otro y pulsa. Puntos en px del contenedor.
function cursor(sel, lt, inicio, desde, hasta, clic) {
  const el = $(sel);
  const k = mueve(P(lt, inicio, clic - inicio - .12));
  el.style.opacity = P(lt, inicio, .25);
  el.style.transform = `translate(${lerp(desde[0], hasta[0], k)}px, ${lerp(desde[1], hasta[1], k)}px) scale(${1 - .22 * Math.max(0, 1 - Math.abs(lt - clic) / .13)})`;
}

const cuenta = (lt, inicio, dur, hasta) => Math.round(hasta * sale(P(lt, inicio, dur)));
const teclea = (texto, lt, inicio, porSegundo = 28) => texto.slice(0, Math.floor(Math.max(0, lt - inicio) * porSegundo));

// Cursor por varios puntos. puntos: [[llega, x, y, clic?], …]; entre dos puntos viaja en `viaje` s y luego descansa.
function ruta(sel, lt, puntos, viaje = .5) {
  const i = Math.max(0, puntos.findLastIndex((p) => lt >= p[0]));
  const A = puntos[i], B = puntos[i + 1] || A;
  const k = A === B ? 1 : mueve(P(lt, Math.max(A[0], B[0] - viaje), Math.min(viaje, B[0] - A[0])));
  const pulso = Math.max(0, ...puntos.filter((p) => p[3]).map((p) => 1 - Math.abs(lt - p[3]) / .13));
  $(sel).style.transform = `translate(${lerp(A[1], B[1], k)}px, ${lerp(A[2], B[2], k)}px) scale(${1 - .2 * pulso})`;
}

// Descubre (o borra, con quita) una capa en círculo desde un punto, con el borde suave. radio: hasta la esquina más lejana.
function revela(sel, k, x, y, radio, { borde = 46, quita = false } = {}) {
  const r = k * (radio + borde);
  const [a, b] = quita ? ['transparent', '#000'] : ['#000', 'transparent'];
  $(sel).style.maskImage = k <= 0 ? `linear-gradient(${b}, ${b})` : k >= 1 ? `linear-gradient(${a}, ${a})`
    : `radial-gradient(circle at ${x}px ${y}px, ${a} ${Math.max(0, r - borde)}px, ${b} ${r}px)`;
}

// Fila de tarjetas que gira sin fin con la del centro más grande. pos: tarjeta centrada, con decimales.
// Las tarjetas van en position: absolute, left y top 50 %.
function carrusel(sel, pos, { lado = .85, hueco = 40 } = {}) {
  const els = $$(sel), n = els.length;
  els.forEach((el, i) => {
    const d = ((((i - pos + n / 2) % n) + n) % n) - n / 2;             // distancia al centro, por el camino corto
    const w = el.offsetWidth, a = Math.abs(d);
    const x = Math.sign(d) * (Math.min(a, 1) * (w * (1 + lado) / 2 + hueco) + Math.max(0, a - 1) * (w * lado + hueco));
    el.style.transform = `translate(-50%, -50%) translateX(${x}px) scale(${lerp(1, lado, Math.min(a, 1))})`;
  });
}

// Muelle amortiguado, en segundos: pasa de 1 y se asienta. Solo para estilos con rebote (cápsula, relato).
const muelle = (t, f = 1.5, freno = 5) => (t <= 0 ? 0 : 1 - Math.exp(-freno * t) * Math.cos(2 * Math.PI * f * t));

// Parte un texto en trozos animables: por letra ('') o por palabra (' '). *asteriscos* = clase acento.
const trozos = (texto, por = '') => texto.split(' ').map((p) => {
  const c = p.startsWith('*') ? ' acento' : '';
  const s = p.replaceAll('*', '');
  return por ? `<span class="tz${c}">${s}</span>` : `<span style="white-space:nowrap">${[...s].map((l) => `<span class="tz${c}">${l}</span>`).join('')}</span>`;
}).join(' ');
// Los hace entrar uno tras otro. estado(el, k, i): qué hace cada trozo con su avance k (0..1).
function reparte(sel, lt, inicio, paso, dur, estado) {
  $$(sel + ' .tz').forEach((el, i) => { el.style.display = 'inline-block'; estado(el, sale(P(lt, inicio + i * paso, dur)), i); });
}

// Desenfoque en una sola dirección, en px: la estela de lo que corre.
function borra(el, x, y = 0) {
  if (Math.abs(x) + Math.abs(y) < .5) { el.style.filter = 'none'; return; }
  if (!el.dataset.borra) {
    el.dataset.borra = 'b' + (borra.n = (borra.n || 0) + 1);
    document.body.insertAdjacentHTML('beforeend', `<svg width="0" height="0" style="position:absolute"><filter id="${el.dataset.borra}" x="-100%" y="-100%" width="300%" height="300%"><feGaussianBlur/></filter></svg>`);
  }
  $(`#${el.dataset.borra} feGaussianBlur`).setAttribute('stdDeviation', `${Math.abs(x)} ${Math.abs(y)}`);
  el.style.filter = `url(#${el.dataset.borra})`;
}
// Lleva un elemento por pos(t) → [x, y] y le pone la estela que corresponde a su velocidad.
function veloz(el, pos, t, { cola = .5, mas = '' } = {}) {
  const [x, y] = pos(t), [a, b] = pos(t - 1 / 60);
  el.style.transform = `translate(${x}px, ${y}px) ${mas}`;
  borra(el, (x - a) * cola, (y - b) * cola);
}

// Frase al ritmo de la voz. tiempos: cuándo entra cada palabra. La actual va plena y las ya dichas se apagan.
function dicta(sel, lt, tiempos, { apagado = .45, dur = .22 } = {}) {
  const els = $$(sel + ' .tz');
  els.forEach((el, i) => {
    const k = sale(P(lt, tiempos[i], dur));
    const firme = el.classList.contains('acento') || i === els.length - 1;
    el.style.display = 'inline-block';
    el.style.opacity = k * (firme ? 1 : lerp(1, apagado, P(lt, tiempos[i + 1], dur)));
    el.style.transform = `translateX(${(1 - k) * 14}px)`;
    el.style.filter = k < 1 ? `blur(${(1 - k) * 10}px)` : 'none';
  });
}

const pon = (el, estilo) => Object.assign((typeof el === 'string' ? $(el) : el).style, estilo);
const tinte = (a, b, k) => `color-mix(in srgb, ${b} ${clamp(k) * 100}%, ${a})`; // color entre a y b

// Letras que entran teñidas del acento y se enfrían hasta el color del texto. El contenido va en trozos().
function tine(sel, lt, inicio, { paso = .035, dur = .4, y = -.3, de = 'var(--acento)', a = 'var(--texto)' } = {}) {
  reparte(sel, lt, inicio, paso, dur, (el, k) => {
    el.style.opacity = P(k, 0, .3);
    el.style.transform = `translateY(${(1 - k) * y}em)`;
    el.style.color = el.classList.contains('acento') ? de : tinte(de, a, P(k, .6, .4));
  });
}

// Ranura: la última palabra de una frase cambia subiendo. Los <i> van apilados en una caja con overflow: hidden.
function ranura(sel, lt, tiempos, dur = .36) {
  $$(sel + ' > i').forEach((el, i) => {
    const y = 115 * (1 - sale(P(lt, tiempos[i], dur))) - 115 * (tiempos[i + 1] === undefined ? 0 : mueve(P(lt, tiempos[i + 1] - dur * .3, dur)));
    el.style.transform = `translateY(${y}%)`;
    el.style.opacity = Math.abs(y) < 114 ? 1 : 0;
  });
}

// Coloca elementos en círculo alrededor de (x, y). radio y escala reciben el índice.
function orbita(sel, giro, radio, x, y, escala = () => 1) {
  const els = $$(sel);
  els.forEach((el, i) => {
    const a = giro + (i / els.length) * 2 * Math.PI, r = radio(i);
    el.style.transform = `translate(-50%, -50%) translate(${x + Math.cos(a) * r}px, ${y + Math.sin(a) * r}px) scale(${escala(i)})`;
  });
}

// Palabras que se enfocan una a una desde el desenfoque, con un leve deslizamiento (estilo aura).
// El contenido va en trozos(texto, ' '). hasta: cuándo se desenfocan para salir.
function enfoca(sel, lt, inicio, { paso = .09, dur = .6, x = 22, blur = 14, hasta = Infinity, fuera = .35 } = {}) {
  reparte(sel, lt, inicio, paso, dur, (el, k, i) => {
    const s = entra(P(lt, hasta + i * paso * .5, fuera));
    el.style.opacity = P(k, 0, .6) * (1 - s);
    el.style.transform = `translateX(${(1 - k - s) * x}px)`;
    el.style.filter = k < 1 || s > 0 ? `blur(${(1 - k + s) * blur}px)` : 'none';
  });
}
