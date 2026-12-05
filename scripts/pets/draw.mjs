// Flat SVG pets in the same style as docs/images/pet-*.jpg.
// ViewBox is 192×192. Feet sit near y=176 so the anchor (96, 180) matches the design.
// The build script rasterizes each frame at 2× (384×384).

const n = (v) => Math.round(v * 10) / 10;

function svg(inner, extra = "") {
  return `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="192" height="192" viewBox="0 0 192 192">
  <defs>
    <clipPath id="frame"><rect width="192" height="192"/></clipPath>
  </defs>
  <g clip-path="url(#frame)">
    ${extra}
    ${inner}
  </g>
</svg>`;
}

function transform(pose, inner) {
  const sx = pose.sx ?? 1;
  const sy = pose.sy ?? 1;
  const rot = pose.rot ?? 0;
  const x = pose.x ?? 0;
  const y = (pose.y ?? 0) + (pose.peek ?? 0);
  return `<g transform="translate(${n(x)} ${n(y)})">
    <g transform="translate(96 148) scale(${n(sx)} ${n(sy)}) rotate(${n(rot)}) translate(-96 -148)">
      ${inner}
    </g>
  </g>`;
}

function shadow(color, pose) {
  const peek = pose.peek ?? 0;
  const drag = pose.drag ?? 0;
  const k = Math.max(0, 1 - peek / 70) * (1 - drag * 0.85);
  if (k < 0.04) return "";
  const rx = 34 * (pose.sx ?? 1);
  return `<ellipse cx="96" cy="180" rx="${n(rx)}" ry="5.5" fill="${color}" opacity="${n(0.28 * k)}"/>`;
}

function crescent(cx, cy, r, color, rot = -18) {
  const dx = r * 0.55;
  const hole = r * 0.72;
  return `<g transform="rotate(${n(rot)} ${n(cx)} ${n(cy)})">
    <path fill="${color}" fill-rule="evenodd" d="M ${n(cx)} ${n(cy - r)}
      a ${n(r)} ${n(r)} 0 1 0 0.01 0 z
      M ${n(cx + dx)} ${n(cy - r * 0.05)}
      a ${n(hole)} ${n(hole)} 0 1 1 -0.01 0 z"/>
  </g>`;
}

function moonFace(cx, cy) {
  return `<path d="M ${n(cx - 5)} ${n(cy)} q 2.2 2.6 4.4 0" fill="none" stroke="#C9854A" stroke-width="1.4" stroke-linecap="round"/>
    <path d="M ${n(cx + 2)} ${n(cy + 1)} q 2.2 2.6 4.4 0" fill="none" stroke="#C9854A" stroke-width="1.4" stroke-linecap="round"/>
    <path d="M ${n(cx - 2)} ${n(cy + 6)} q 3.2 2.8 6.2 0" fill="none" stroke="#C9854A" stroke-width="1.3" stroke-linecap="round"/>`;
}

function star(cx, cy, r, color) {
  const pts = [];
  for (let i = 0; i < 8; i++) {
    const rad = (Math.PI / 4) * i - Math.PI / 2;
    const len = i % 2 === 0 ? r : r * 0.42;
    pts.push(`${n(cx + Math.cos(rad) * len)} ${n(cy + Math.sin(rad) * len)}`);
  }
  return `<polygon points="${pts.join(" ")}" fill="${color}"/>`;
}

function eyeOpen(cx, cy, r, pose, iris, pupil, outline) {
  const open = Math.max(0.15, Math.min(1.15, pose.eye ?? 1));
  const look = pose.pupil ?? 0;
  return `<g transform="translate(${n(cx)} ${n(cy)}) scale(1 ${n(open)}) translate(${n(-cx)} ${n(-cy)})">
    <circle cx="${n(cx)}" cy="${n(cy)}" r="${n(r)}" fill="${iris}"/>
    <circle cx="${n(cx + look)}" cy="${n(cy + r * 0.08)}" r="${n(r * 0.55)}" fill="${pupil}"/>
    <circle cx="${n(cx - r * 0.32)}" cy="${n(cy - r * 0.32)}" r="${n(r * 0.28)}" fill="#fff"/>
    <circle cx="${n(cx + r * 0.28)}" cy="${n(cy + r * 0.32)}" r="${n(r * 0.12)}" fill="#fff"/>
  </g>
  ${open > 0.45 ? lashes(cx, cy, r, outline) : ""}`;
}

function lashes(cx, cy, r, stroke) {
  const y = cy - r * 0.72;
  return `<path d="M ${n(cx - r * 0.85)} ${n(y + 2)} q ${n(r * 0.12)} ${n(-r * 0.55)} ${n(r * 0.38)} ${n(-r * 0.12)}" fill="none" stroke="${stroke}" stroke-width="1.7" stroke-linecap="round"/>
    <path d="M ${n(cx - r * 0.15)} ${n(y - 1)} q ${n(r * 0.05)} ${n(-r * 0.5)} ${n(r * 0.32)} 0" fill="none" stroke="${stroke}" stroke-width="1.7" stroke-linecap="round"/>
    <path d="M ${n(cx + r * 0.45)} ${n(y + 1)} q ${n(r * 0.18)} ${n(-r * 0.4)} ${n(r * 0.28)} ${n(r * 0.05)}" fill="none" stroke="${stroke}" stroke-width="1.6" stroke-linecap="round"/>`;
}

function eyeClosed(cx, cy, r, stroke, lash) {
  return `<path d="M ${n(cx - r)} ${n(cy)} Q ${n(cx)} ${n(cy + r * 0.55)} ${n(cx + r)} ${n(cy)}" fill="none" stroke="${stroke}" stroke-width="2.4" stroke-linecap="round"/>
    ${lash ? lashes(cx, cy - r * 0.15, r * 0.8, stroke) : ""}`;
}

function eyes(x1, x2, y, r, pose, iris, pupil, outline, { closedLash = true } = {}) {
  if ((pose.eye ?? 1) < 0.2) {
    return eyeClosed(x1, y, r, outline, closedLash) + eyeClosed(x2, y, r, outline, closedLash);
  }
  return eyeOpen(x1, y, r, pose, iris, pupil, outline) + eyeOpen(x2, y, r, pose, iris, pupil, outline);
}

function mouth(cx, cy, pose, lip) {
  const kind = pose.mouth ?? "smile";
  const open = pose.mouthOpen ?? 0.3;
  if (kind === "yawn") {
    const h = 5 + open * 12;
    return `<ellipse cx="${n(cx)}" cy="${n(cy + h * 0.35)}" rx="10" ry="${n(h)}" fill="#4A3030"/>
      <ellipse cx="${n(cx)}" cy="${n(cy + h * 0.85)}" rx="5.5" ry="${n(Math.max(2.2, h * 0.28))}" fill="#E9899A"/>`;
  }
  if (kind === "o") {
    return `<ellipse cx="${n(cx)}" cy="${n(cy + 3)}" rx="5.2" ry="6.2" fill="#4A3030"/>
      <ellipse cx="${n(cx)}" cy="${n(cy + 6)}" rx="3" ry="2.2" fill="#E9899A"/>`;
  }
  if (kind === "open" || kind === "talk") {
    const h = 3.2 + open * 7;
    return `<ellipse cx="${n(cx)}" cy="${n(cy + 2)}" rx="7.2" ry="${n(h)}" fill="#5A3838"/>
      <ellipse cx="${n(cx)}" cy="${n(cy + 2 + h * 0.35)}" rx="4.2" ry="${n(h * 0.42)}" fill="#E9899A"/>`;
  }
  if (kind === "flat") {
    return `<path d="M ${n(cx - 8)} ${n(cy + 2)} H ${n(cx + 8)}" fill="none" stroke="${lip}" stroke-width="2.3" stroke-linecap="round"/>`;
  }
  const depth = kind === "happy" ? 9 : 6.5;
  const fill = kind === "happy" ? `<path d="M ${n(cx - 8)} ${n(cy + 1)} Q ${n(cx)} ${n(cy + depth)} ${n(cx + 8)} ${n(cy + 1)} Z" fill="#F3A8B4"/>` : "";
  return `${fill}<path d="M ${n(cx - 11)} ${n(cy)} Q ${n(cx)} ${n(cy + depth)} ${n(cx + 11)} ${n(cy)}" fill="none" stroke="${lip}" stroke-width="2.4" stroke-linecap="round"/>`;
}

function blush(x, y, rx, color) {
  return `<ellipse cx="${n(x)}" cy="${n(y)}" rx="${n(rx)}" ry="${n(rx * 0.62)}" fill="${color}" opacity="0.85"/>`;
}

function limb(x, y, angle, length, color, outline, pawR, pad) {
  const theta = (angle * Math.PI) / 180;
  const x2 = x + Math.sin(theta) * length;
  const y2 = y + Math.cos(theta) * length;
  const sw = pawR * 1.65;
  const padMark = pad
    ? `<ellipse cx="${n(x2)}" cy="${n(y2 + pawR * 0.15)}" rx="${n(pawR * 0.42)}" ry="${n(pawR * 0.34)}" fill="${pad}"/>`
    : "";
  return `<line x1="${n(x)}" y1="${n(y)}" x2="${n(x2)}" y2="${n(y2)}" stroke="${outline}" stroke-width="${n(sw + 3.2)}" stroke-linecap="round"/>
    <line x1="${n(x)}" y1="${n(y)}" x2="${n(x2)}" y2="${n(y2)}" stroke="${color}" stroke-width="${n(sw)}" stroke-linecap="round"/>
    <circle cx="${n(x2)}" cy="${n(y2)}" r="${n(pawR)}" fill="${color}" stroke="${outline}" stroke-width="2.3"/>
    ${padMark}`;
}

function showArm(angle, pose) {
  return (pose.drag ?? 0) > 0.4 || angle > 85 || angle < -5;
}

function holdSign(pose, color, outline, pad) {
  const k = pose.sign ?? 0;
  if (k < 0.12) return "";
  const len = 22 + 56 * k;
  return limb(68, 126, 192, len, color, outline, 8, pad) + limb(124, 126, 168, len, color, outline, 8, pad);
}

function zzz(pose) {
  const amount = pose.zzz ?? 0;
  if (amount < 0.05) return "";
  const drift = (amount * 18) % 10;
  const glyph = (x, y, s, opacity) =>
    `<path d="M ${n(x)} ${n(y)} h ${n(s)} l ${n(-s)} ${n(s * 0.8)} h ${n(s)}" fill="none" stroke="#8E9BE0" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" opacity="${opacity}"/>`;
  return `<g opacity="${n(Math.min(1, amount + 0.2))}">
    ${glyph(132, 36 - drift, 12, 1)}
    ${glyph(146, 22 - drift * 0.6, 9, 0.75)}
    ${glyph(156, 12 - drift * 0.3, 7, 0.5)}
  </g>`;
}

function sparks(pose) {
  const a = pose.spark ?? 0;
  if (a < 0.05) return "";
  return `<g opacity="${n(a)}">
    ${star(34, 48, 6, "#FFE08A")}
    ${star(158, 42, 5, "#FFE08A")}
    ${star(150, 68, 3.5, "#C9B6F5")}
  </g>`;
}

function signBoard(pose, outline) {
  const raised = pose.sign ?? 0;
  if (raised < 0.05) return "";
  const y = 6 + (1 - raised) * 36;
  return `<g transform="translate(48 ${n(y)})" opacity="${n(Math.min(1, raised + 0.15))}">
    <rect width="84" height="44" rx="10" fill="#FFF9F1" stroke="${outline}" stroke-width="2.6"/>
  </g>`;
}

function pawPads(cx, cy, r, color) {
  return `<ellipse cx="${n(cx)}" cy="${n(cy + r * 0.15)}" rx="${n(r * 0.38)}" ry="${n(r * 0.32)}" fill="${color}"/>
    <circle cx="${n(cx - r * 0.32)}" cy="${n(cy - r * 0.28)}" r="${n(r * 0.16)}" fill="${color}"/>
    <circle cx="${n(cx)}" cy="${n(cy - r * 0.4)}" r="${n(r * 0.16)}" fill="${color}"/>
    <circle cx="${n(cx + r * 0.32)}" cy="${n(cy - r * 0.28)}" r="${n(r * 0.16)}" fill="${color}"/>`;
}

function kitten(pose) {
  const o = "#C4956C";
  const cream = "#FFF3E6";
  const orange = "#F6B56A";
  const orangeDeep = "#E9964A";
  const headRot = pose.headRot ?? 0;
  const ear = pose.ear ?? 0;
  const tail = pose.tail ?? 0;
  const leg = pose.leg ?? 0;
  const drag = pose.drag ?? 0;
  const arms = (pose.sign ?? 0) > 0.15
    ? holdSign(pose, cream, o, "#F0A8B8")
    : `${showArm(pose.armL ?? 35, pose) ? limb(72, 118, pose.armL ?? 35, pose.armL > 100 ? 30 : 28, cream, o, 8, "#F0A8B8") : ""}
    ${showArm(pose.armR ?? 35, pose) ? limb(122, 116, pose.armR ?? 35, 30, cream, o, 8, "#F0A8B8") : ""}`;
  return `
    <g transform="rotate(${n(tail)} 124 146)">
      <path d="M118 142 C146 136 174 154 162 172 C152 184 132 176 124 160 C136 166 150 158 142 146 Z" fill="${orange}" stroke="${o}" stroke-width="3"/>
      <path d="M146 150 C156 156 158 166 152 170" fill="none" stroke="${cream}" stroke-width="5" stroke-linecap="round"/>
      <path d="M136 146 C144 150 146 156 140 160" fill="none" stroke="${orangeDeep}" stroke-width="4" stroke-linecap="round"/>
    </g>
    <ellipse cx="98" cy="140" rx="40" ry="30" fill="${cream}" stroke="${o}" stroke-width="3.2"/>
    <ellipse cx="98" cy="148" rx="24" ry="16" fill="#FFF9F4"/>
    <g transform="translate(96 92) rotate(${n(headRot)}) translate(-96 -92)">
      <g transform="rotate(${n(-4 + ear)} 74 70)">
        <path d="M64 92 C56 62 70 34 90 48 C98 56 96 84 84 96 Z" fill="${orange}" stroke="${o}" stroke-width="3"/>
        <path d="M70 86 C66 66 76 48 86 56 C90 66 88 84 80 90 Z" fill="#F8C8C4"/>
      </g>
      <g transform="rotate(${n(4 - ear)} 122 70)">
        <path d="M128 92 C136 62 122 34 102 48 C94 56 96 84 108 96 Z" fill="${cream}" stroke="${o}" stroke-width="3"/>
        <path d="M122 86 C126 66 116 48 106 56 C102 66 104 84 112 90 Z" fill="#F8C8C4"/>
      </g>
      <circle cx="96" cy="86" r="44" fill="${cream}" stroke="${o}" stroke-width="3.2"/>
      <path d="M58 78 C60 52 82 46 96 62 C84 70 70 78 62 96 C52 90 54 82 58 78 Z" fill="${orange}"/>
      ${eyes(80, 114, 86, 12.5, pose, "#5C3E30", "#1C140F", o)}
      ${blush(64, 102, 8, "#F6C2CA")}
      ${blush(128, 102, 8, "#F6C2CA")}
      <ellipse cx="96" cy="100" rx="4.2" ry="3.2" fill="#F3A3B4"/>
      ${mouth(96, 108, pose, "#D4897A")}
      ${crescent(108, 40, 13, "#C5B4EE", -24)}
      ${star(124, 34, 3.2, "#D7CCF6")}
    </g>
    ${arms}
    <g transform="translate(${n(leg * 3)} ${n(Math.abs(leg) * 1.5 + drag * 6)})">
      <ellipse cx="78" cy="164" rx="16" ry="13" fill="${cream}" stroke="${o}" stroke-width="3"/>
      ${pawPads(78, 166, 8, "#F0A8B8")}
    </g>
    <g transform="translate(${n(-leg * 3)} ${n(drag * 6)})">
      <ellipse cx="114" cy="166" rx="16" ry="13" fill="${cream}" stroke="${o}" stroke-width="3"/>
      ${pawPads(114, 168, 8, "#F0A8B8")}
    </g>
    ${signBoard(pose, o)}
  `;
}

function fox(pose) {
  const o = "#D4783C";
  const orange = "#F08B3C";
  const white = "#FFF8F2";
  const headRot = pose.headRot ?? 0;
  const ear = pose.ear ?? 0;
  const tail = pose.tail ?? 0;
  const leg = pose.leg ?? 0;
  const drag = pose.drag ?? 0;
  const arms = (pose.sign ?? 0) > 0.15
    ? holdSign(pose, orange, o, "#F3B4C2")
    : `${showArm(pose.armL ?? 35, pose) ? limb(70, 120, pose.armL ?? 35, 26, orange, o, 8, "#F3B4C2") : ""}
    ${showArm(pose.armR ?? 35, pose) ? limb(124, 118, pose.armR ?? 35, (pose.armR ?? 0) > 100 ? 46 : 28, orange, o, 8, "#F3B4C2") : ""}`;
  return `
    <g transform="rotate(${n(tail)} 132 140)">
      <path d="M112 132 C150 112 186 150 168 176 C156 192 128 180 120 156 C134 168 158 156 150 136 Z" fill="${orange}" stroke="${o}" stroke-width="3.1"/>
      <path d="M156 154 C172 150 182 166 170 178 C160 186 146 176 148 164 Z" fill="${white}" stroke="${o}" stroke-width="2.4"/>
    </g>
    <ellipse cx="96" cy="142" rx="40" ry="30" fill="${orange}" stroke="${o}" stroke-width="3.2"/>
    <ellipse cx="96" cy="150" rx="26" ry="18" fill="${white}"/>
    <g transform="translate(96 90) rotate(${n(headRot)}) translate(-96 -90)">
      <g transform="rotate(${n(-6 + ear)} 70 62)">
        <path d="M78 96 L62 34 L104 70 Z" fill="${orange}" stroke="${o}" stroke-width="3" stroke-linejoin="round"/>
        <path d="M78 88 L70 48 L96 72 Z" fill="#F8D0D6"/>
      </g>
      <g transform="rotate(${n(6 - ear)} 122 62)">
        <path d="M114 96 L130 34 L88 70 Z" fill="${orange}" stroke="${o}" stroke-width="3" stroke-linejoin="round"/>
        <path d="M114 88 L122 48 L96 72 Z" fill="#F8D0D6"/>
      </g>
      <circle cx="96" cy="92" r="42" fill="${orange}" stroke="${o}" stroke-width="3.2"/>
      <ellipse cx="96" cy="108" rx="28" ry="20" fill="${white}"/>
      ${eyes(80, 114, 90, 12, pose, "#5A3C2E", "#1A120E", o)}
      ${blush(66, 106, 7.5, "#F8C4C8")}
      ${blush(126, 106, 7.5, "#F8C4C8")}
      <ellipse cx="96" cy="104" rx="5" ry="3.6" fill="#3A2C28"/>
      ${mouth(96, 114, pose, "#E07A55")}
      ${crescent(96, 62, 10, "#B7C0F4", -8)}
      ${star(112, 54, 2.8, "#D5DBF8")}
    </g>
    ${arms}
    <g transform="translate(${n(leg * 3)} ${n(drag * 6)})">
      <ellipse cx="76" cy="166" rx="15" ry="12" fill="${white}" stroke="${o}" stroke-width="2.8"/>
      ${pawPads(76, 168, 7.5, "#F3B4C2")}
    </g>
    <g transform="translate(${n(-leg * 3)} ${n(Math.abs(leg) + drag * 6)})">
      <ellipse cx="112" cy="168" rx="15" ry="12" fill="${white}" stroke="${o}" stroke-width="2.8"/>
      ${pawPads(112, 170, 7.5, "#F3B4C2")}
    </g>
    ${signBoard(pose, o)}
  `;
}

function penguin(pose) {
  const o = "#1B3058";
  const navy = "#2A4580";
  const headRot = pose.headRot ?? 0;
  const leg = pose.leg ?? 0;
  const drag = pose.drag ?? 0;
  const leftAngle = pose.armL ?? -36;
  const rightAngle = pose.armR ?? 36;
  const arms = (pose.sign ?? 0) > 0.15
    ? holdSign(pose, navy, o, null)
    : `${limb(62, 124, leftAngle, leftAngle > 80 ? 40 : 26, navy, o, 7.5, null)}
    ${limb(130, 124, rightAngle, rightAngle > 80 ? 40 : 26, navy, o, 7.5, null)}`;
  return `
    <g transform="translate(${n(-leg * 5)} ${n(drag * 4)})">
      <ellipse cx="78" cy="174" rx="16" ry="8" fill="#F6A24C" stroke="${o}" stroke-width="2.6"/>
      <path d="M68 174 H88 M73 171 V176 M83 171 V176" stroke="${o}" stroke-width="1.4" stroke-linecap="round"/>
    </g>
    <g transform="translate(${n(leg * 5)} ${n(drag * 4)})">
      <ellipse cx="116" cy="174" rx="16" ry="8" fill="#F6A24C" stroke="${o}" stroke-width="2.6"/>
      <path d="M106 174 H126 M111 171 V176 M121 171 V176" stroke="${o}" stroke-width="1.4" stroke-linecap="round"/>
    </g>
    <ellipse cx="96" cy="128" rx="46" ry="52" fill="${navy}" stroke="${o}" stroke-width="3.2"/>
    <ellipse cx="96" cy="142" rx="30" ry="34" fill="#FFFFFF"/>
    <g transform="translate(96 78) rotate(${n(headRot)}) translate(-96 -78)">
      <ellipse cx="78" cy="78" rx="22" ry="24" fill="#FFFFFF"/>
      <ellipse cx="116" cy="78" rx="22" ry="24" fill="#FFFFFF"/>
      ${eyes(78, 116, 80, 11, pose, "#1A2340", "#0C1020", o, { closedLash: false })}
      ${(pose.eye ?? 1) >= 0.2 ? `<path d="M66 66 Q78 62 90 68" fill="none" stroke="${o}" stroke-width="2" stroke-linecap="round"/>
        <path d="M104 68 Q116 62 128 66" fill="none" stroke="${o}" stroke-width="2" stroke-linecap="round"/>` : ""}
      ${blush(62, 96, 6, "#F8C6CC")}
      ${blush(130, 96, 6, "#F8C6CC")}
      <path d="M88 96 L96 108 L104 96 Q96 100 88 96 Z" fill="#F6A24C" stroke="${o}" stroke-width="2" stroke-linejoin="round"/>
      <path d="M92 100 L96 106 L100 100" fill="#E8883C"/>
      ${pose.mouth === "smile" || pose.mouth === "flat" || !pose.mouth ? "" : mouth(96, 114, pose, "#E8883C")}
      <g transform="translate(96 26)">
        ${crescent(-2, 0, 15, "#F6D56A", -16)}
        ${moonFace(-8, -1)}
      </g>
    </g>
    ${arms}
    ${signBoard(pose, o)}
  `;
}

function cloud(pose) {
  const o = "#8EABD8";
  const rub = (pose.armL ?? 0) > 85 ? Math.min(1, ((pose.armL ?? 0) - 85) / 80) : 0;
  const lift = (pose.armR ?? 0) > 85 ? Math.min(1, ((pose.armR ?? 0) - 85) / 80) : 0;
  const sign = pose.sign ?? 0;
  const drag = pose.drag ?? 0;
  const puffX = 36 + rub * 28 - sign * 6;
  const puffY = 132 - rub * 24 - sign * 70 + drag * 10;
  const pawX = 158 - Math.max(lift * 24, sign * 78);
  const pawY = 140 - Math.max(lift * 48, sign * 96) + drag * 8;
  const eye = pose.eye ?? 0.12;
  const face = eye < 0.2
    ? `${eyeClosed(74, 104, 12, "#3E527F", true)}${eyeClosed(118, 104, 12, "#3E527F", true)}`
    : eyes(74, 118, 102, 11, { ...pose, eye }, "#3E527F", "#243456", "#3E527F", { closedLash: true });
  return `
    <g opacity="0.95">
      ${star(150, 36, 7, "#F8D56A")}
      ${star(168, 58, 4, "#A9C6F5")}
      ${star(176, 86, 3.4, "#F8D56A")}
      <g transform="translate(164 62)">${crescent(0, 0, 14, "#F8D56A", 16)}
        ${moonFace(-6, -1)}
      </g>
    </g>
    ${star(132, 58, 6.5, "#F8D56A")}
    <path d="M46 128
      C30 128 26 108 42 102
      C36 82 58 70 76 82
      C84 58 118 54 132 76
      C154 64 176 82 168 104
      C188 110 184 136 162 138
      C156 156 118 162 96 148
      C74 164 48 152 46 128 Z" fill="#F7FBFF" stroke="${o}" stroke-width="3.4" stroke-linejoin="round"/>
    <ellipse cx="78" cy="78" rx="28" ry="22" fill="#FFFFFF" stroke="${o}" stroke-width="3"/>
    <ellipse cx="118" cy="86" rx="36" ry="26" fill="#F7FBFF" stroke="${o}" stroke-width="3"/>
    <ellipse cx="96" cy="118" rx="46" ry="28" fill="#F7FBFF"/>
    <ellipse cx="70" cy="124" rx="22" ry="14" fill="#E4F0FC" opacity="0.65"/>
    ${blush(62, 118, 8, "#F8C6D0")}
    ${blush(128, 118, 8, "#F8C6D0")}
    ${face}
    ${mouth(96, 126, pose, "#5C6E9A")}
    <g transform="translate(${n(puffX)} ${n(puffY)})">
      <circle cx="0" cy="0" r="10" fill="#FFFFFF" stroke="${o}" stroke-width="2.4"/>
      <circle cx="12" cy="4" r="8" fill="#FFFFFF" stroke="${o}" stroke-width="2.4"/>
      <circle cx="6" cy="10" r="7" fill="#FFFFFF" stroke="${o}" stroke-width="2.4"/>
    </g>
    <g transform="translate(${n(pawX)} ${n(pawY)}) rotate(${n(lift * -20)})">
      <ellipse cx="0" cy="0" rx="14" ry="11" fill="#C5D7F2" stroke="${o}" stroke-width="2.6"/>
      <path d="M -6 2 Q 0 8 6 2" fill="none" stroke="${o}" stroke-width="1.4" stroke-linecap="round"/>
    </g>
    ${signBoard(pose, o)}
  `;
}

const DRAW = { kitten, fox, penguin, cloud };

export function frameSvg(species, pose) {
  const body = DRAW[species](pose);
  const shadowColor = species === "penguin" || species === "cloud" ? "#C5D0E4" : "#E4D0C0";
  return svg(transform(pose, body), `${shadow(shadowColor, pose)}${zzz(pose)}${sparks(pose)}`);
}
