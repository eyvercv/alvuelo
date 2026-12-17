/* Barra de vidrio: svgGlass de Liquid Glass. Copyright (c) 2026 tombanaszek1-sketch. Licencia MIT, completa en licencias/liquid-glass-MIT.txt */
{
let svgHost = null, svgCount = 0;
// Chromium engines expose userAgentData (desktop + Android); Safari, Firefox and every iOS browser do not
const renderSvgBackdrop = !!navigator.userAgentData?.brands?.some((b) => b.brand === 'Chromium');
function svgGlass(el, { refract = 16 } = {}) {
  if (el.classList.contains('lg-svg-glass') || el.classList.contains('lg-css-glass')) return;   // already wired
  if (!renderSvgBackdrop) { el.classList.add('lg-css-glass'); return; }
  if (!svgHost) {
    svgHost = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svgHost.setAttribute('width', '0');
    svgHost.setAttribute('height', '0');
    svgHost.setAttribute('aria-hidden', 'true');
    svgHost.style.position = 'absolute';
    document.body.append(svgHost);
  }
  const id = `lg-svg-${++svgCount}`;
  svgHost.insertAdjacentHTML('beforeend',
    `<filter id="${id}" x="0" y="0" width="100%" height="100%" primitiveUnits="userSpaceOnUse" color-interpolation-filters="sRGB">` +
    `<feImage x="0" y="0" width="1" height="1" preserveAspectRatio="none" result="map"/>` +
    `<feDisplacementMap in="SourceGraphic" in2="map" scale="0" xChannelSelector="R" yChannelSelector="G"/></filter>`);
  const filter = svgHost.lastElementChild, img = filter.firstElementChild, disp = filter.lastElementChild;
  const build = () => {
    const w = el.offsetWidth, h = el.offsetHeight;
    if (!w || !h) return;
    const hw = w / 2, hh = h / 2, hmin = Math.min(hw, hh);
    const r = Math.min(parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0, hmin);
    const bez = hmin * .95, K = Math.max(.42 * r, 1);
    const c = document.createElement('canvas');
    c.width = w; c.height = h;
    const g = c.getContext('2d'), data = g.createImageData(w, h), d = data.data;
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const qx = x + .5 - hw, qy = y + .5 - hh;
      let fd, nx, ny;
      if (r > hmin - 1) {   // pill / circle: exact distance
        const ax = Math.max(Math.abs(qx) - (hw - r), 0) * Math.sign(qx), ay = Math.max(Math.abs(qy) - (hh - r), 0) * Math.sign(qy);
        const len = Math.hypot(ax, ay) || 1;
        fd = r - len; nx = ax / len; ny = ay / len;
      } else {              // rounded rect: soft-min field, no creases on the diagonals
        const ex = hw - Math.abs(qx), ey = hh - Math.abs(qy), m = Math.min(ex, ey);
        const wx = Math.exp(-(ex - m) / K), wy = Math.exp(-(ey - m) / K), l = Math.hypot(wx, wy);
        fd = m - K * Math.log(wx + wy); nx = Math.sign(qx) * wx / l; ny = Math.sign(qy) * wy / l;
      }
      const k = 1 - Math.min(Math.max(fd / bez, 0), 1);
      const b = k * k * .45 + (1 - Math.sqrt(Math.max(1 - k * k, 0))) * .55;
      const i = (y * w + x) * 4;
      d[i] = 128 + nx * b * 127;
      d[i + 1] = 128 + ny * b * 127;
      d[i + 2] = 128;
      d[i + 3] = 255;
    }
    g.putImageData(data, 0, 0);
    img.setAttribute('href', c.toDataURL());
    img.setAttribute('width', w);
    img.setAttribute('height', h);
    disp.setAttribute('scale', refract * 2);
  };
  el.classList.add('lg-svg-glass');
  el.style.backdropFilter = `url(#${id}) saturate(1.5) brightness(1.04)`;
  new ResizeObserver(build).observe(el);
}
const nav = document.querySelector('nav');
svgGlass(nav, { refract: +nav.dataset.refract });
if (nav.classList.contains('lg-svg-glass')) nav.style.backdropFilter += ' blur(3px)';
}
