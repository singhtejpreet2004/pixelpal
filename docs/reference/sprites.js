// HD pixel sprite library — 64x64 grid per frame (cell 2 on a 128px canvas).
// Characters: suit, thot, nerd, cat. Feet anchored ~rows 54-57.
// Anims: sleep, irr, think, work, land, scared, freak (+idle blink, hero).
const P = {
  dk:'#2A2117', hr:'#4A3A28', sk:'#F2B29B', skSh:'#DE9E85', blush:'#EFA184',
  su:'#4A4550', ssh:'#36323B', suHi:'#57525E',
  gy:'#8B8B92', gsh:'#6F6F77', wh:'#F5F1EA', cr:'#EFE6D8', ln:'#CFC4AE',
  br:'#6B4A35', nv:'#2C3E63', yl:'#F2C464', ylDim:'#C9A254', bl:'#9CCBE8', tie:'#E8734A',
  pk:'#E8638C', pkH:'#F5A8C0', pkD:'#D14E77', drS:'#DDD5C5',
  hnav:'#22304A', hpat:'#E8EDF2', blz:'#7A808C', blzS:'#5E636E', or:'#E07030', snk:'#6FA8DC', lens:'#DDE8F0',
  cbod:'#8A7358', ccrm:'#E8DCC8', cdk:'#5E4C38', cpk:'#E8A0B8', cno:'#E87080', cmo:'#5A2E30', ctg:'#C96A78',
  dbod:'#A85C30', ddk:'#7A3E1E', dch:'#D9924E', dear:'#D9A08A', dtg:'#E88090',
  kr:'#D93A3A', krS:'#B02E2E', krP:'#F2B5B5', dhr:'#3A2418', dhrH:'#5E3E28', gsk:'#E8A878', gskS:'#D08858', gfl:'#C43030'
};
function mk(ctx, cell) { return (x, y, col, w = 1, h = 1) => { ctx.fillStyle = col; ctx.fillRect(x * cell, y * cell, w * cell, h * cell); }; }

// ---------- SUIT GUY ----------
export function manBody(px, o = {}) {
  const oy = o.oy || 0, ox = o.ox || 0, tilt = o.tilt || 0;
  const cr2 = o.crouch ? 4 : 0, hd = (o.headDrop || 0) + cr2;
  const ts = Math.round(tilt * 2), hs = Math.round(tilt * 3);
  const jT = 32 + cr2 + oy, pT = 44 + cr2 + oy, hT = 12 + oy + hd;
  if (o.legs !== 'none') {
    const gnd = 54 + oy;
    px(18 + ox, pT, P.gy, 28, 4); px(42 + ox, pT, P.gsh, 4, 4);
    px(18 + ox, pT + 4, P.gy, 12, gnd - (pT + 4)); px(27 + ox, pT + 4, P.gsh, 3, gnd - (pT + 4));
    px(34 + ox, pT + 4, P.gy, 12, gnd - (pT + 4)); px(43 + ox, pT + 4, P.gsh, 3, gnd - (pT + 4));
    const sh = o.legs === 'tucked' ? 2 : 3;
    px(17 + ox, gnd, P.dk, 9, sh); px(33 + ox, gnd, P.dk, 9, sh);
    px(18 + ox, gnd, P.suHi, 3, 1); px(34 + ox, gnd, P.suHi, 3, 1);
  }
  px(16 + ox + ts, jT, P.su, 32, 14);
  px(44 + ox + ts, jT, P.ssh, 4, 14);
  px(18 + ox + ts, jT, P.suHi, 28, 1);
  px(24 + ox + ts, jT + 1, P.ssh, 2, 2); px(25 + ox + ts, jT + 3, P.ssh, 2, 2); px(26 + ox + ts, jT + 5, P.ssh, 2, 2);
  px(38 + ox + ts, jT + 1, P.ssh, 2, 2); px(37 + ox + ts, jT + 3, P.ssh, 2, 2); px(36 + ox + ts, jT + 5, P.ssh, 2, 2);
  px(26 + ox + ts, jT, P.wh, 12, 2); px(28 + ox + ts, jT + 2, P.wh, 8, 4); px(29 + ox + ts, jT + 6, P.wh, 6, 2);
  px(30 + ox + ts, jT + 1, P.tie, 4, 2); px(30 + ox + ts, jT + 3, P.tie, 4, 5); px(31 + ox + ts, jT + 8, P.tie, 2, 2);
  px(20 + ox + ts, jT + 4, P.tie, 3, 2);
  px(28 + ox + ts, jT + 10, P.dk, 1, 1); px(28 + ox + ts, jT + 12, P.dk, 1, 1);
  const A = o.arms || 'down';
  if (A === 'down') {
    px(10 + ox + ts, jT + 2, P.su, 6, 10); px(48 + ox + ts, jT + 2, P.su, 6, 10); px(52 + ox + ts, jT + 2, P.ssh, 2, 10);
    px(11 + ox + ts, jT + 11, P.wh, 4, 1); px(49 + ox + ts, jT + 11, P.wh, 4, 1);
    px(11 + ox + ts, jT + 12, P.sk, 4, 3); px(49 + ox + ts, jT + 12, P.sk, 4, 3);
  } else if (A === 'half') {
    px(8 + ox + ts, jT - 2, P.su, 6, 6); px(50 + ox + ts, jT - 2, P.su, 6, 6); px(54 + ox + ts, jT - 2, P.ssh, 2, 6);
    px(9 + ox + ts, jT - 3, P.wh, 4, 1); px(51 + ox + ts, jT - 3, P.wh, 4, 1);
    px(9 + ox + ts, jT - 7, P.sk, 4, 4); px(51 + ox + ts, jT - 7, P.sk, 4, 4);
  } else if (A === 'up') {
    px(12 + ox + ts, hT + 8, P.su, 4, 8); px(48 + ox + ts, hT + 8, P.su, 4, 8);
    px(10 + ox + ts, hT + 6, P.su, 2, 2); px(52 + ox + ts, hT + 6, P.su, 2, 2);
    px(9 + ox + ts, hT + 2, P.sk, 4, 4); px(51 + ox + ts, hT + 2, P.sk, 4, 4);
  } else if (A === 'chin') {
    px(10 + ox + ts, jT + 2, P.su, 6, 10);
    px(11 + ox + ts, jT + 11, P.wh, 4, 1); px(11 + ox + ts, jT + 12, P.sk, 4, 3);
    px(48 + ox + ts, jT + 2, P.su, 6, 6);
    px(41 + ox + ts, jT, P.su, 8, 3);
    px(36 + ox + ts, jT - 2, P.sk, 5, 3);
  }
  const hx = ox + hs;
  px(25 + hx, hT, P.dk, 16, 1);
  px(22 + hx, hT + 1, P.dk, 21, 1);
  px(20 + hx, hT + 2, P.dk, 24, 1);
  px(19 + hx, hT + 3, P.dk, 26, 1);
  px(18 + hx, hT + 4, P.dk, 27, 2);
  px(20 + hx, hT + 6, P.dk, 25, 2);
  px(27 + hx, hT + 1, P.hr, 9, 1); px(24 + hx, hT + 2, P.hr, 7, 1); px(22 + hx, hT + 3, P.hr, 5, 1);
  px(19 + hx, hT + 8, P.dk, 3, 7); px(43 + hx, hT + 8, P.dk, 3, 5);
  px(22 + hx, hT + 8, P.sk, 21, 12);
  px(41 + hx, hT + 8, P.skSh, 2, 12);
  px(23 + hx, hT + 19, P.skSh, 18, 1);
  px(19 + hx, hT + 12, P.sk, 2, 3); px(44 + hx, hT + 12, P.sk, 2, 3);
  px(20 + hx, hT + 13, P.skSh, 1, 1); px(44 + hx, hT + 13, P.skSh, 1, 1);
  const eT = hT + 10, es = hx;
  if (o.eyes === 'closed') { px(26 + es, eT + 3, P.dk, 4, 1); px(35 + es, eT + 3, P.dk, 4, 1); }
  else if (o.eyes === 'squint') { px(26 + es, eT + 2, P.dk, 4, 2); px(35 + es, eT + 2, P.dk, 4, 2); }
  else if (o.eyes === 'up') { px(26 + es, eT, P.wh, 4, 5); px(35 + es, eT, P.wh, 4, 5); px(27 + es, eT, P.dk, 2, 3); px(36 + es, eT, P.dk, 2, 3); }
  else if (o.eyes === 'scared') { px(25 + es, eT - 1, P.wh, 5, 6); px(34 + es, eT - 1, P.wh, 5, 6); px(27 + es, eT + 1, P.dk, 2, 2); px(36 + es, eT + 1, P.dk, 2, 2); }
  else { px(26 + es, eT, P.wh, 4, 5); px(35 + es, eT, P.wh, 4, 5); px(27 + es, eT + 1, P.dk, 2, 3); px(36 + es, eT + 1, P.dk, 2, 3); }
  if (o.brows === 'angry') { px(25 + es, eT - 3, P.dk, 2, 1); px(27 + es, eT - 2, P.dk, 2, 1); px(37 + es, eT - 3, P.dk, 2, 1); px(35 + es, eT - 2, P.dk, 2, 1); }
  else if (o.brows === 'soft') { px(26 + es, eT - 4, P.dk, 4, 1); px(35 + es, eT - 4, P.dk, 4, 1); }
  else { px(26 + es, eT - 3, P.dk, 4, 1); px(35 + es, eT - 3, P.dk, 4, 1); }
  px(31 + es, eT + 3, P.skSh, 2, 3); px(30 + es, eT + 5, P.skSh, 4, 1);
  const my = hT + 16;
  px(29 + es, my, P.dk, 7, 2);
  px(27 + es, my, P.dk, 2, 1); px(36 + es, my, P.dk, 2, 1);
  px(26 + es, my - 1, P.dk, 1, 1); px(38 + es, my - 1, P.dk, 1, 1);
  if (o.mouth === 'open') px(30 + es, my + 2, '#B0563F', 4, 2);
  if (o.blush) { px(23 + es, eT + 5, P.blush, 3, 2); px(39 + es, eT + 5, P.blush, 3, 2); }
  return hT;
}

// ---------- THOT CHICK ----------
export function thotBody(px, o = {}) {
  const oy = o.oy || 0, ox = o.ox || 0, tilt = o.tilt || 0;
  const cr2 = o.crouch ? 4 : 0, hd = (o.headDrop || 0) + cr2;
  const ts = Math.round(tilt * 2), hs = Math.round(tilt * 3) + ox;
  const dT = 30 + cr2 + oy, hT = 8 + oy + hd;
  // legs + boots
  if (o.legs !== 'none') {
    const gnd = 54 + oy, lT = dT + 16;
    px(26 + ox, lT, P.sk, 4, gnd - lT); px(34 + ox, lT, P.sk, 4, gnd - lT);
    px(28 + ox, lT, P.skSh, 1, gnd - lT); px(36 + ox, lT, P.skSh, 1, gnd - lT);
    const sh = o.legs === 'tucked' ? 2 : 3;
    px(24 + ox, gnd, P.wh, 8, sh); px(33 + ox, gnd, P.wh, 8, sh);
    if (sh === 3) { px(24 + ox, gnd + 2, P.drS, 8, 1); px(33 + ox, gnd + 2, P.drS, 8, 1); }
    px(26 + ox, gnd, P.pk, 2, 1); px(35 + ox, gnd, P.pk, 2, 1);
  }
  // neck + dress
  px(30 + hs, hT + 20, P.sk, 4, 2);
  const hws = [7,7,7,7,7,7,7,7,8,8,9,9,10,10,11,11];
  for (let r = 0; r < 16; r++) {
    const hw = hws[r];
    px(32 - hw + ox + ts, dT + r, P.wh, hw * 2, 1);
    px(32 + hw - 2 + ox + ts, dT + r, P.drS, 2, 1);
  }
  px(25 + ox + ts, dT, P.pk, 14, 1);
  px(21 + ox + ts, dT + 15, P.pk, 22, 1);
  // arms
  const A = o.arms || 'down';
  if (A === 'down') {
    px(22 + ox + ts, dT + 1, P.sk, 3, 9); px(39 + ox + ts, dT + 1, P.sk, 3, 9);
  } else if (A === 'half') {
    px(20 + ox + ts, dT - 2, P.sk, 3, 5); px(41 + ox + ts, dT - 2, P.sk, 3, 5);
    px(20 + ox + ts, dT - 6, P.sk, 3, 3); px(41 + ox + ts, dT - 6, P.sk, 3, 3);
  } else if (A === 'up') {
    px(18 + ox + ts, dT - 8, P.sk, 3, 9); px(43 + ox + ts, dT - 8, P.sk, 3, 9);
    px(17 + ox + ts, dT - 11, P.sk, 3, 3); px(44 + ox + ts, dT - 11, P.sk, 3, 3);
  } else if (A === 'chin') {
    px(22 + ox + ts, dT + 1, P.sk, 3, 9);
    px(39 + ox + ts, dT + 1, P.sk, 3, 4);
    px(35 + ox + ts, dT - 2, P.sk, 6, 2);
    px(33 + ox + ts, dT - 5, P.sk, 3, 3);
  }
  // hair top + face
  px(24 + hs, hT, P.pk, 16, 1);
  px(21 + hs, hT + 1, P.pk, 22, 1);
  px(19 + hs, hT + 2, P.pk, 26, 1);
  px(18 + hs, hT + 3, P.pk, 28, 2);
  px(17 + hs, hT + 5, P.pk, 29, 1);
  px(26 + hs, hT + 1, P.pkH, 8, 1); px(23 + hs, hT + 2, P.pkH, 6, 1);
  px(21 + hs, hT + 8, P.sk, 22, 12);
  px(41 + hs, hT + 8, P.skSh, 2, 12);
  px(18 + hs, hT + 6, P.pk, 28, 1);
  px(20 + hs, hT + 7, P.pk, 4, 1); px(26 + hs, hT + 7, P.pk, 5, 1); px(34 + hs, hT + 7, P.pk, 4, 1); px(40 + hs, hT + 7, P.pk, 4, 1);
  px(17 + hs, hT + 6, P.pk, 4, 9); px(43 + hs, hT + 6, P.pk, 4, 9);
  px(45 + hs, hT + 6, P.pkD, 2, 9);
  px(14 + hs, hT + 12, P.pk, 4, 3); px(46 + hs, hT + 12, P.pk, 4, 3);
  px(12 + hs, hT + 13, P.pk, 2, 2); px(50 + hs, hT + 13, P.pkD, 2, 2);
  // eyes — huge, heavy-lined, half-lidded (ref: Scott Pilgrim style, not cute)
  const eT = hT + 11, es = hs;
  if (o.eyes === 'closed') { px(22 + es, eT + 2, P.dk, 7, 1); px(35 + es, eT + 2, P.dk, 7, 1); px(21 + es, eT + 3, P.dk, 1, 1); px(42 + es, eT + 3, P.dk, 1, 1); }
  else if (o.eyes === 'squint') { px(22 + es, eT - 1, P.dk, 7, 2); px(35 + es, eT - 1, P.dk, 7, 2); px(22 + es, eT + 1, P.wh, 7, 2); px(35 + es, eT + 1, P.wh, 7, 2); px(25 + es, eT + 1, P.dk, 3, 2); px(37 + es, eT + 1, P.dk, 3, 2); }
  else if (o.eyes === 'scared') { px(21 + es, eT - 2, P.dk, 8, 1); px(35 + es, eT - 2, P.dk, 8, 1); px(21 + es, eT - 1, P.wh, 8, 6); px(35 + es, eT - 1, P.wh, 8, 6); px(24 + es, eT + 1, P.dk, 2, 2); px(38 + es, eT + 1, P.dk, 2, 2); }
  else if (o.eyes === 'up') { px(22 + es, eT - 2, P.dk, 7, 2); px(35 + es, eT - 2, P.dk, 7, 2); px(22 + es, eT, P.wh, 7, 4); px(35 + es, eT, P.wh, 7, 4); px(25 + es, eT, P.dk, 4, 2); px(36 + es, eT, P.dk, 4, 2); px(26 + es, eT, P.wh, 1, 1); px(37 + es, eT, P.wh, 1, 1); }
  else {
    px(22 + es, eT - 2, P.dk, 7, 2); px(35 + es, eT - 2, P.dk, 7, 2);
    px(21 + es, eT - 1, P.dk, 1, 2); px(42 + es, eT - 1, P.dk, 1, 2);
    px(22 + es, eT, P.wh, 7, 4); px(35 + es, eT, P.wh, 7, 4);
    px(25 + es, eT, P.dk, 4, 3); px(36 + es, eT, P.dk, 4, 3);
    px(26 + es, eT + 1, P.wh, 1, 1); px(37 + es, eT + 1, P.wh, 1, 1);
  }
  if (o.brows === 'angry') { px(23 + es, eT - 5, P.dk, 3, 1); px(25 + es, eT - 4, P.dk, 2, 1); px(38 + es, eT - 5, P.dk, 3, 1); px(36 + es, eT - 4, P.dk, 2, 1); }
  if (o.blush) { px(21 + es, eT + 6, P.pkH, 3, 2); px(40 + es, eT + 6, P.pkH, 3, 2); }
  if (o.mouth === 'open') px(29 + es, hT + 16, '#8A3A48', 5, 3);
  else { px(29 + es, hT + 18, P.dk, 4, 1); px(33 + es, hT + 17, P.dk, 2, 1); }
  return hT;
}

// ---------- NERD ----------
export function nerdBody(px, o = {}) {
  const oy = o.oy || 0, ox = o.ox || 0, tilt = o.tilt || 0;
  const cr2 = o.crouch ? 4 : 0, hd = (o.headDrop || 0) + cr2;
  const ts = Math.round(tilt * 2), hs = Math.round(tilt * 3) + ox;
  const jT = 30 + cr2 + oy, hT = 10 + oy + hd;
  if (o.legs !== 'none') {
    const gnd = 54 + oy, sT = jT + 12, lT = sT + 7;
    px(20 + ox, sT, P.nv, 24, 4);
    px(20 + ox, sT + 4, P.nv, 10, 3); px(34 + ox, sT + 4, P.nv, 10, 3);
    px(23 + ox, lT, P.sk, 4, Math.max(0, 52 + oy - lT)); px(37 + ox, lT, P.sk, 4, Math.max(0, 52 + oy - lT));
    px(22 + ox, gnd - 2, P.wh, 6, 2); px(36 + ox, gnd - 2, P.wh, 6, 2);
    const sh = o.legs === 'tucked' ? 2 : 3;
    px(21 + ox, gnd, P.snk, 8, sh - 1); px(35 + ox, gnd, P.snk, 8, sh - 1);
    px(21 + ox, gnd + sh - 1, P.wh, 8, 1); px(35 + ox, gnd + sh - 1, P.wh, 8, 1);
  }
  // blazer + shirt + tie
  px(17 + ox + ts, jT, P.blz, 30, 12);
  px(44 + ox + ts, jT, P.blzS, 3, 12);
  px(24 + ox + ts, jT, P.blzS, 2, 3); px(38 + ox + ts, jT, P.blzS, 2, 3);
  px(26 + ox + ts, jT, P.wh, 12, 2); px(28 + ox + ts, jT + 2, P.wh, 8, 3);
  px(30 + ox + ts, jT, P.or, 4, 2); px(31 + ox + ts, jT + 2, P.or, 3, 6);
  const A = o.arms || 'down';
  if (A === 'down') {
    px(11 + ox + ts, jT + 2, P.blz, 5, 9); px(48 + ox + ts, jT + 2, P.blz, 5, 9); px(51 + ox + ts, jT + 2, P.blzS, 2, 9);
    px(12 + ox + ts, jT + 11, P.sk, 3, 3); px(49 + ox + ts, jT + 11, P.sk, 3, 3);
    px(50 + ox + ts, jT + 13, '#8A3E1E', 1, 2);
    px(46 + ox + ts, jT + 15, '#B85C30', 9, 6); px(46 + ox + ts, jT + 15, '#8A3E1E', 9, 2); px(50 + ox + ts, jT + 17, P.yl, 2, 1);
  } else if (A === 'half') {
    px(9 + ox + ts, jT - 2, P.blz, 5, 5); px(50 + ox + ts, jT - 2, P.blz, 5, 5);
    px(10 + ox + ts, jT - 6, P.sk, 3, 3); px(51 + ox + ts, jT - 6, P.sk, 3, 3);
  } else if (A === 'up') {
    px(12 + ox + ts, hT + 8, P.blz, 4, 8); px(48 + ox + ts, hT + 8, P.blz, 4, 8);
    px(10 + ox + ts, hT + 3, P.sk, 3, 3); px(51 + ox + ts, hT + 3, P.sk, 3, 3);
  } else if (A === 'chin') {
    px(11 + ox + ts, jT + 2, P.blz, 5, 9); px(12 + ox + ts, jT + 11, P.sk, 3, 3);
    px(48 + ox + ts, jT + 2, P.blz, 5, 5);
    px(41 + ox + ts, jT, P.blz, 8, 3);
    px(36 + ox + ts, jT - 2, P.sk, 4, 3);
  }
  // hair + patch
  px(24 + hs, hT, P.hnav, 16, 1);
  px(21 + hs, hT + 1, P.hnav, 22, 1);
  px(20 + hs, hT + 2, P.hnav, 25, 2);
  px(19 + hs, hT + 4, P.hnav, 26, 2);
  px(25 + hs, hT, P.hpat, 5, 1); px(23 + hs, hT + 1, P.hpat, 6, 1); px(22 + hs, hT + 2, P.hpat, 4, 1);
  px(19 + hs, hT + 6, P.hnav, 3, 6); px(42 + hs, hT + 6, P.hnav, 3, 6);
  // face
  px(22 + hs, hT + 6, P.sk, 20, 14);
  px(40 + hs, hT + 6, P.skSh, 2, 14);
  px(19 + hs, hT + 11, P.sk, 2, 3); px(43 + hs, hT + 11, P.sk, 2, 3);
  // glasses
  const eT = hT + 9, es = hs;
  px(24 + es, eT, P.lens, 6, 5); px(34 + es, eT, P.lens, 6, 5);
  px(23 + es, eT - 1, P.dk, 8, 1); px(33 + es, eT - 1, P.dk, 8, 1);
  px(23 + es, eT + 5, P.dk, 8, 1); px(33 + es, eT + 5, P.dk, 8, 1);
  px(23 + es, eT, P.dk, 1, 5); px(30 + es, eT, P.dk, 1, 5); px(33 + es, eT, P.dk, 1, 5); px(40 + es, eT, P.dk, 1, 5);
  px(31 + es, eT + 1, P.dk, 2, 1); px(21 + es, eT + 1, P.dk, 2, 1); px(41 + es, eT + 1, P.dk, 2, 1);
  px(28 + es, eT + 1, '#FFFFFF', 1, 2); px(27 + es, eT + 3, '#FFFFFF', 1, 1);
  px(38 + es, eT + 1, '#FFFFFF', 1, 2); px(37 + es, eT + 3, '#FFFFFF', 1, 1);
  if (o.eyes === 'closed') { px(25 + es, eT + 2, P.dk, 4, 1); px(35 + es, eT + 2, P.dk, 4, 1); }
  else if (o.eyes === 'squint') { px(26 + es, eT + 2, P.dk, 2, 2); px(36 + es, eT + 2, P.dk, 2, 2); }
  else if (o.eyes === 'scared') { px(27 + es, eT + 2, P.dk, 1, 2); px(37 + es, eT + 2, P.dk, 1, 2); }
  else if (o.eyes === 'up') { px(26 + es, eT, P.dk, 2, 2); px(36 + es, eT, P.dk, 2, 2); }
  else { px(26 + es, eT + 1, P.dk, 2, 3); px(36 + es, eT + 1, P.dk, 2, 3); }
  if (o.brows === 'angry') { px(24 + es, eT - 3, P.dk, 3, 1); px(26 + es, eT - 2, P.dk, 2, 1); px(37 + es, eT - 3, P.dk, 3, 1); px(36 + es, eT - 2, P.dk, 2, 1); }
  else if (o.brows === 'soft') { px(25 + es, eT - 3, P.dk, 4, 1); px(35 + es, eT - 3, P.dk, 4, 1); }
  else { px(24 + es, eT - 2, P.dk, 4, 1); px(36 + es, eT - 2, P.dk, 4, 1); }
  if (o.mouth === 'open') px(29 + es, hT + 16, '#B0563F', 5, 2);
  else px(30 + es, hT + 17, P.dk, 3, 1);
  if (o.blush) { px(23 + es, eT + 7, P.blush, 3, 1); px(38 + es, eT + 7, P.blush, 3, 1); }
  return hT;
}

// ---------- CAT ----------
export function catBody(px, o = {}) {
  const oy = o.oy || 0, ox = o.ox || 0, tilt = o.tilt || 0;
  const cr2 = o.crouch ? 3 : 0, hd = (o.headDrop || 0) + cr2;
  const hs = Math.round(tilt * 3) + ox;
  const hT = 8 + oy + hd, bT = 30 + oy + cr2;
  // body
  px(18 + ox, bT + 2, P.cbod, 28, Math.max(0, 54 + oy - (bT + 2)));
  px(16 + ox, bT + 12, P.cbod, 4, Math.max(0, 54 + oy - (bT + 12)));
  px(44 + ox, bT + 12, P.cbod, 4, Math.max(0, 54 + oy - (bT + 12)));
  px(22 + ox, bT, P.ccrm, 20, Math.max(0, 54 + oy - bT));
  // tail
  px(48 + ox, bT + 14, P.cbod, 3, 4); px(50 + ox, bT + 10, P.cbod, 3, 4); px(49 + ox, bT + 8, P.cdk, 3, 2);
  // feet
  if (o.legs !== 'none') {
    const gnd = 54 + oy, sh = o.legs === 'tucked' ? 2 : 3;
    px(22 + ox, gnd, P.ccrm, 9, sh); px(34 + ox, gnd, P.ccrm, 9, sh);
    px(25 + ox, gnd + 1, P.cdk, 1, sh - 1); px(28 + ox, gnd + 1, P.cdk, 1, sh - 1);
    px(37 + ox, gnd + 1, P.cdk, 1, sh - 1); px(40 + ox, gnd + 1, P.cdk, 1, sh - 1);
  }
  // ears — tall, pointed, set wide (ref: pop cat)
  px(14 + hs, hT, P.cbod, 3, 2); px(13 + hs, hT + 2, P.cbod, 6, 2); px(12 + hs, hT + 4, P.cbod, 8, 2); px(15 + hs, hT + 2, P.cpk, 3, 3);
  px(47 + hs, hT, P.cbod, 3, 2); px(45 + hs, hT + 2, P.cbod, 6, 2); px(44 + hs, hT + 4, P.cbod, 8, 2); px(46 + hs, hT + 2, P.cpk, 3, 3);
  // head — wide and flat-topped
  px(14 + hs, hT + 4, P.cbod, 36, 3);
  px(12 + hs, hT + 6, P.cbod, 40, 16);
  px(19 + hs, hT + 9, P.ccrm, 28, 13);
  px(12 + hs, hT + 4, P.cdk, 9, 6);
  px(26 + hs, hT + 4, P.cdk, 2, 3); px(32 + hs, hT + 4, P.cdk, 2, 3); px(38 + hs, hT + 4, P.cdk, 2, 3);
  // eyes — big, black, set wide
  const eT = hT + 11, es = hs;
  if (o.eyes === 'closed') { px(20 + es, eT + 2, P.dk, 6, 1); px(38 + es, eT + 2, P.dk, 6, 1); }
  else if (o.eyes === 'squint') { px(20 + es, eT + 1, P.dk, 6, 2); px(38 + es, eT + 1, P.dk, 6, 2); }
  else if (o.eyes === 'scared') { px(19 + es, eT - 1, P.dk, 7, 5); px(37 + es, eT - 1, P.dk, 7, 5); px(20 + es, eT - 1, P.wh, 2, 2); px(38 + es, eT - 1, P.wh, 2, 2); }
  else { px(20 + es, eT, P.dk, 6, 4); px(38 + es, eT, P.dk, 6, 4); px(21 + es, eT, P.wh, 2, 1); px(39 + es, eT, P.wh, 2, 1); }
  // whiskers, nose, mouth
  px(9 + es, eT + 5, P.cdk, 4, 1); px(51 + es, eT + 5, P.cdk, 4, 1);
  if (o.mouth === 'open') {
    px(24 + es, eT + 4, P.cmo, 17, 9); px(26 + es, eT + 13, P.cmo, 13, 1);
    px(24 + es, eT + 4, P.ccrm, 1, 1); px(40 + es, eT + 4, P.ccrm, 1, 1);
    px(27 + es, eT + 10, P.ctg, 11, 2);
    px(31 + es, eT + 2, P.cno, 3, 2);
  } else {
    px(31 + es, eT + 5, P.cno, 3, 2);
    px(27 + es, eT + 8, P.cdk, 4, 1); px(33 + es, eT + 8, P.cdk, 4, 1); px(31 + es, eT + 7, P.cdk, 2, 1);
  }
  // paws (drawn over head so they read in front)
  const A = o.arms || 'down';
  if (A === 'half') { px(11 + hs, hT + 18, P.ccrm, 5, 5); px(48 + hs, hT + 18, P.ccrm, 5, 5); }
  else if (A === 'up') { px(9 + hs, hT + 10, P.ccrm, 5, 5); px(50 + hs, hT + 10, P.ccrm, 5, 5); }
  else if (A === 'chin') { px(37 + hs, hT + 20, P.ccrm, 6, 4); }
  return hT;
}

// ---------- DOG (dachshund) ----------
export function dogBody(px, o = {}) {
  const oy = o.oy || 0, ox = o.ox || 0, tilt = o.tilt || 0;
  const cr2 = o.crouch ? 3 : 0, hd = (o.headDrop || 0) + cr2;
  const hs = Math.round(tilt * 3) + ox;
  const hT = 8 + oy + hd, bT = 30 + oy + cr2;
  // body + haunches + chest
  px(18 + ox, bT + 2, P.dbod, 28, Math.max(0, 54 + oy - (bT + 2)));
  px(15 + ox, bT + 12, P.dbod, 5, Math.max(0, 54 + oy - (bT + 12)));
  px(44 + ox, bT + 12, P.dbod, 5, Math.max(0, 54 + oy - (bT + 12)));
  px(24 + ox, bT, P.dch, 16, Math.max(0, 54 + oy - bT));
  // wagging tail
  const tw = Math.round(tilt * 2);
  px(48 + ox, bT + 14, P.dbod, 4, 3); px(51 + ox + tw, bT + 10, P.dbod, 3, 4); px(52 + ox + tw, bT + 8, P.ddk, 2, 2);
  // feet
  if (o.legs !== 'none') {
    const gnd = 54 + oy, sh = o.legs === 'tucked' ? 2 : 3;
    px(21 + ox, gnd, P.dbod, 9, sh); px(34 + ox, gnd, P.dbod, 9, sh);
    px(24 + ox, gnd + 1, P.ddk, 1, sh - 1); px(27 + ox, gnd + 1, P.ddk, 1, sh - 1);
    px(37 + ox, gnd + 1, P.ddk, 1, sh - 1); px(40 + ox, gnd + 1, P.ddk, 1, sh - 1);
  }
  // hanging right ear
  px(44 + hs, hT + 6, P.ddk, 5, 12); px(45 + hs, hT + 8, P.dear, 2, 8);
  // head
  px(18 + hs, hT + 4, P.dbod, 28, 4);
  px(16 + hs, hT + 6, P.dbod, 32, 16);
  px(21 + hs, hT + 4, P.ddk, 7, 2); px(36 + hs, hT + 4, P.ddk, 7, 2);
  // raised left ear
  px(16 + hs, hT + 2, P.ddk, 5, 4); px(12 + hs, hT - 1, P.ddk, 5, 4); px(8 + hs, hT - 4, P.ddk, 5, 4);
  px(13 + hs, hT, P.dear, 3, 2); px(9 + hs, hT - 3, P.dear, 3, 2);
  // muzzle + nose
  px(26 + hs, hT + 12, P.dch, 12, 8);
  px(29 + hs, hT + 10, P.ddk, 6, 4); px(30 + hs, hT + 11, '#4E4E52', 2, 1);
  // eyes
  const eT = hT + 7, es = hs;
  if (o.eyes === 'closed') { px(21 + es, eT + 1, P.dk, 5, 1); px(38 + es, eT + 1, P.dk, 5, 1); }
  else if (o.eyes === 'squint') { px(21 + es, eT, P.dk, 5, 2); px(38 + es, eT, P.dk, 5, 2); }
  else if (o.eyes === 'scared') { px(20 + es, eT - 1, P.wh, 6, 4); px(37 + es, eT - 1, P.wh, 6, 4); px(22 + es, eT, P.dk, 2, 2); px(39 + es, eT, P.dk, 2, 2); }
  else { px(21 + es, eT, P.dk, 4, 3); px(38 + es, eT, P.dk, 4, 3); px(22 + es, eT, P.wh, 1, 1); px(39 + es, eT, P.wh, 1, 1); }
  // mouth + tongue (out by default, like the reference)
  if (o.mouth === 'open') { px(27 + es, hT + 17, P.cmo, 10, 4); px(29 + es, hT + 19, P.dtg, 6, 3); }
  else { px(27 + es, hT + 17, P.ddk, 10, 1); px(26 + es, hT + 16, P.ddk, 2, 1); px(36 + es, hT + 16, P.ddk, 2, 1); px(30 + es, hT + 18, P.dtg, 4, 3); }
  // paws
  const A = o.arms || 'down';
  if (A === 'half') { px(12 + hs, hT + 16, P.dch, 5, 5); px(47 + hs, hT + 16, P.dch, 5, 5); }
  else if (A === 'up') { px(10 + hs, hT + 8, P.dch, 5, 5); px(49 + hs, hT + 8, P.dch, 5, 5); }
  else if (A === 'chin') { px(36 + hs, hT + 19, P.dch, 6, 4); }
  return hT;
}

// ---------- DESI GIRL ----------
export function desiBody(px, o = {}) {
  const oy = o.oy || 0, ox = o.ox || 0, tilt = o.tilt || 0;
  const cr2 = o.crouch ? 4 : 0, hd = (o.headDrop || 0) + cr2;
  const ts = Math.round(tilt * 2), hs = Math.round(tilt * 3) + ox;
  const dT = 30 + cr2 + oy, hT = 8 + oy + hd;
  // salwar + red flats
  if (o.legs !== 'none') {
    const gnd = 54 + oy, lT = dT + 18;
    px(22 + ox, lT, P.wh, 9, Math.max(0, gnd - lT)); px(33 + ox, lT, P.wh, 9, Math.max(0, gnd - lT));
    px(29 + ox, lT, P.drS, 2, Math.max(0, gnd - lT)); px(40 + ox, lT, P.drS, 2, Math.max(0, gnd - lT));
    px(23 + ox, gnd - 1, P.drS, 7, 1); px(34 + ox, gnd - 1, P.drS, 7, 1);
    const sh = o.legs === 'tucked' ? 2 : 3;
    px(24 + ox, gnd, P.gfl, 8, sh); px(33 + ox, gnd, P.gfl, 8, sh);
  }
  // neck + kurta
  px(30 + hs, hT + 20, P.gsk, 4, 2);
  for (let r = 0; r < 18; r++) { const w = r < 6 ? 8 : 9; px(32 - w + ox + ts, dT + r, P.kr, w * 2, 1); px(32 + w - 2 + ox + ts, dT + r, P.krS, 2, 1); }
  px(30 + ox + ts, dT, P.gsk, 4, 1); px(31 + ox + ts, dT + 1, P.gsk, 2, 1);
  px(29 + ox + ts, dT, P.wh, 1, 2); px(34 + ox + ts, dT, P.wh, 1, 2);
  px(30 + ox + ts, dT + 2, P.yl, 4, 1); px(31 + ox + ts, dT + 3, P.yl, 2, 1);
  [[27,5],[36,7],[30,10],[25,13],[38,14],[33,16]].forEach(p => px(p[0] + ox + ts, dT + p[1], P.krP, 2, 2));
  px(32 + ox + ts, dT + 14, P.krS, 1, 4);
  // arms (kurta sleeves, white cuffs)
  const A = o.arms || 'down';
  if (A === 'down') {
    px(20 + ox + ts, dT + 1, P.kr, 4, 10); px(40 + ox + ts, dT + 1, P.kr, 4, 10); px(43 + ox + ts, dT + 1, P.krS, 1, 10);
    px(20 + ox + ts, dT + 10, P.wh, 4, 1); px(40 + ox + ts, dT + 10, P.wh, 4, 1);
    px(20 + ox + ts, dT + 11, P.gsk, 3, 3); px(41 + ox + ts, dT + 11, P.gsk, 3, 3);
  } else if (A === 'half') {
    px(18 + ox + ts, dT - 2, P.kr, 4, 5); px(42 + ox + ts, dT - 2, P.kr, 4, 5);
    px(18 + ox + ts, dT - 3, P.wh, 4, 1); px(42 + ox + ts, dT - 3, P.wh, 4, 1);
    px(18 + ox + ts, dT - 7, P.gsk, 4, 4); px(42 + ox + ts, dT - 7, P.gsk, 4, 4);
  } else if (A === 'up') {
    px(16 + ox + ts, dT - 8, P.kr, 4, 9); px(44 + ox + ts, dT - 8, P.kr, 4, 9);
    px(16 + ox + ts, dT - 11, P.gsk, 3, 3); px(45 + ox + ts, dT - 11, P.gsk, 3, 3);
  } else if (A === 'chin') {
    px(20 + ox + ts, dT + 1, P.kr, 4, 10); px(20 + ox + ts, dT + 10, P.wh, 4, 1); px(20 + ox + ts, dT + 11, P.gsk, 3, 3);
    px(40 + ox + ts, dT + 1, P.kr, 4, 5);
    px(35 + ox + ts, dT - 1, P.kr, 6, 3);
    px(33 + ox + ts, dT - 4, P.gsk, 3, 3);
  }
  // hair — center part, side sweeps, braid with white tassel
  px(23 + hs, hT, P.dhr, 18, 1);
  px(20 + hs, hT + 1, P.dhr, 24, 1);
  px(19 + hs, hT + 2, P.dhr, 26, 2);
  px(18 + hs, hT + 4, P.dhr, 28, 2);
  px(25 + hs, hT + 1, P.dhrH, 5, 1); px(34 + hs, hT + 1, P.dhrH, 5, 1);
  px(17 + hs, hT + 6, P.dhr, 4, 9); px(43 + hs, hT + 6, P.dhr, 4, 9);
  px(21 + hs, hT + 6, P.dhr, 22, 2);
  // face
  px(21 + hs, hT + 8, P.gsk, 22, 12);
  px(41 + hs, hT + 8, P.gskS, 2, 12);
  // braid (left) + tassel
  px(16 + hs, hT + 12, P.dhr, 3, 4); px(15 + hs, hT + 16, P.dhr, 3, 4); px(16 + hs, hT + 20, P.dhr, 3, 4); px(15 + hs, hT + 24, P.dhr, 3, 3);
  px(15 + hs, hT + 27, P.wh, 3, 4);
  // bindi + gold earrings
  px(31 + hs, hT + 9, '#C42B2B', 2, 2);
  px(19 + hs, hT + 14, P.yl, 2, 2); px(43 + hs, hT + 14, P.yl, 2, 2);
  // eyes
  const eT = hT + 11, es = hs;
  px(23 + es, eT - 1, P.dk, 6, 1); px(35 + es, eT - 1, P.dk, 6, 1);
  if (o.eyes === 'closed') { px(23 + es, eT + 2, P.dk, 6, 1); px(35 + es, eT + 2, P.dk, 6, 1); }
  else if (o.eyes === 'squint') { px(23 + es, eT + 1, P.dk, 6, 2); px(35 + es, eT + 1, P.dk, 6, 2); }
  else if (o.eyes === 'scared') { px(22 + es, eT, P.wh, 7, 5); px(34 + es, eT, P.wh, 7, 5); px(25 + es, eT + 1, P.dk, 2, 2); px(37 + es, eT + 1, P.dk, 2, 2); }
  else if (o.eyes === 'up') { px(23 + es, eT, P.wh, 6, 4); px(35 + es, eT, P.wh, 6, 4); px(26 + es, eT, P.dk, 3, 2); px(36 + es, eT, P.dk, 3, 2); }
  else { px(23 + es, eT, P.wh, 6, 4); px(35 + es, eT, P.wh, 6, 4); px(25 + es, eT + 1, '#4E2E1A', 3, 3); px(36 + es, eT + 1, '#4E2E1A', 3, 3); }
  if (o.brows === 'angry') { px(23 + es, eT - 3, P.dk, 3, 1); px(25 + es, eT - 2, P.dk, 2, 1); px(38 + es, eT - 3, P.dk, 3, 1); px(36 + es, eT - 2, P.dk, 2, 1); }
  else { px(23 + es, eT - 3, P.dk, 4, 1); px(37 + es, eT - 3, P.dk, 4, 1); }
  // nose + open smile with teeth
  px(31 + es, eT + 3, P.gskS, 2, 2);
  if (o.mouth === 'open') px(28 + es, hT + 16, '#7A2E2C', 7, 3);
  else { px(29 + es, hT + 17, '#7A2E2C', 6, 2); px(30 + es, hT + 17, P.wh, 4, 1); }
  if (o.blush) { px(22 + es, eT + 5, P.blush, 3, 2); px(39 + es, eT + 5, P.blush, 3, 2); }
  return hT;
}

const BODIES = { suit: manBody, thot: thotBody, nerd: nerdBody, cat: catBody, dog: dogBody, desi: desiBody };
const HANDC = { suit: P.sk, thot: P.sk, nerd: P.sk, cat: P.ccrm, dog: P.dch, desi: P.gsk };
const HEADTOP = { suit: 12, thot: 8, nerd: 10, cat: 8, dog: 8, desi: 8 };

// ---------- shared scene props ----------
function zee(px, x, y, s, col) { px(x, y, col, s, 1); for (let i = 1; i < s - 1; i++) px(x + s - 1 - i, y + i, col, 1, 1); px(x, y + s - 1, col, s, 1); }
function book(px, t) {
  px(16, t - 8, P.cr, 13, 1); px(35, t - 8, P.cr, 13, 1);
  px(14, t - 7, P.cr, 17, 1); px(33, t - 7, P.cr, 17, 1);
  px(12, t - 6, P.cr, 40, 2);
  px(17, t - 5, P.ln, 10, 1); px(37, t - 5, P.ln, 10, 1);
  px(10, t - 4, P.br, 44, 2);
  px(31, t - 7, P.br, 2, 3);
}
function steam(px, v) {
  const pts = { A: [[6,38],[8,36],[6,32],[9,28]], B: [[8,38],[6,34],[9,30],[6,26]], C: [[6,38],[9,34],[6,30],[9,26],[11,22]] }[v];
  pts.forEach((p, i) => px(p[0], p[1], i < 3 ? P.wh : P.cr, 2, 2));
}
function desk(px, hx, hc) {
  px(34, 36, P.dk, 24, 15);
  px(35, 37, '#3A3125', 1, 13);
  px(44, 41, P.cr, 4, 1); px(44, 42, P.cr, 1, 2); px(47, 42, P.cr, 1, 2); px(44, 44, P.cr, 4, 1);
  px(33, 50, '#3A3125', 25, 1); px(32, 51, P.dk, 27, 2);
  px(3, 42, P.cr, 8, 10); px(3, 45, P.br, 8, 2);
  px(1, 44, P.cr, 2, 1); px(0, 45, P.cr, 2, 4); px(1, 49, P.cr, 2, 1);
  px(37 + hx, 35, hc, 4, 3); px(43 + hx, 37, hc, 4, 3);
}
function bulb(px, on, rays) {
  const bx = 45, by = 2, g = on ? P.yl : P.ylDim;
  px(bx + 2, by, g, 6, 1); px(bx + 1, by + 1, g, 8, 2); px(bx, by + 3, g, 10, 3); px(bx + 1, by + 6, g, 8, 1); px(bx + 3, by + 7, g, 4, 1);
  if (on) px(bx + 3, by + 2, P.wh, 3, 3); else px(bx + 4, by + 3, P.br, 2, 2);
  px(bx + 3, by + 8, P.gy, 4, 1); px(bx + 3, by + 9, P.gsh, 4, 1); px(bx + 4, by + 10, P.gy, 2, 1);
  if (rays) {
    px(bx - 4, by + 4, P.yl, 3, 1); px(bx + 11, by + 4, P.yl, 3, 1); px(bx + 4, by - 2, P.yl, 2, 1);
    px(bx - 2, by, P.yl, 1, 1); px(bx + 11, by, P.yl, 1, 1);
  }
}

// ---------- animation choreography (shared across characters) ----------
function frame(px, who, id, i) {
  const body = BODIES[who], hc = HANDC[who], catOpen = (who === 'cat' || who === 'dog') ? 'open' : undefined;
  if (id === 'sleep') {
    const hd = [2, 1, 0, 0, 1, 2][i];
    body(px, { headDrop: hd, eyes: 'closed', arms: 'down' });
    book(px, HEADTOP[who] + hd);
    const zp = [[50,18],[52,14],[54,10],[56,6],[57,2],[58,0]];
    const zA = i, zB = (i + 3) % 6;
    zee(px, zp[zA][0], zp[zA][1], zA < 3 ? 4 : 5, zA < 4 ? P.yl : P.cr);
    zee(px, zp[zB][0], zp[zB][1], zB < 3 ? 4 : 5, zB < 4 ? P.yl : P.cr);
  }
  if (id === 'irr') {
    const tilt = [-1, 0, 1, 0, -1, 0][i];
    const arms = ['half','up','half','up','half','down'][i];
    body(px, { tilt, arms, oy: i === 3 ? -2 : 0, brows: i === 5 ? 'soft' : 'angry', blush: i !== 5, mouth: catOpen });
    if (i === 1 || i === 3) {
      [[4,20],[2,28],[4,36]].forEach(p => px(p[0], p[1], P.dk, 4, 2));
      [[56,20],[58,28],[56,36]].forEach(p => px(p[0], p[1], P.dk, 4, 2));
      px(48, 4, P.dk, 2, 3); px(52, 6, P.dk, 2, 3);
    }
    if (i === 3) { px(12, 58, P.cr, 4, 2); px(48, 58, P.cr, 4, 2); }
  }
  if (id === 'think') {
    body(px, { arms: 'chin', eyes: 'up', brows: 'soft' });
    if (i === 0) px(44, 20, P.cr, 2, 2);
    else if (i === 1) { px(43, 22, P.cr, 2, 2); px(46, 16, P.cr, 3, 3); }
    else if (i === 2) bulb(px, false, false);
    else bulb(px, true, i === 4);
  }
  if (id === 'work') {
    body(px, { ox: -4, eyes: 'squint', arms: 'none', headDrop: [0,1,0,0,1,0][i] });
    desk(px, i % 2 ? 4 : 0, hc);
    steam(px, ['A','B','C','A','B','C'][i]);
    px([48,52,50,49,53,51][i], [32,30,33,31,29,32][i], P.dk, 3, 1);
    if (i === 1 || i === 4) px(54, 30, P.dk, 2, 1);
    if (i === 3 || i === 4) { px(41, 15, P.bl, 1, 1); px(40, 16, P.bl, 2, 3); }
  }
  if (id === 'scared') {
    const j = [-1, 1, -1, 1, -1, 1][i];
    body(px, { ox: j, arms: 'half', eyes: 'scared', brows: 'soft', mouth: 'open' });
    if (i % 2) { px(8, 26, P.dk, 2, 1); px(54, 26, P.dk, 2, 1); px(10, 34, P.dk, 2, 1); px(52, 34, P.dk, 2, 1); }
    if (i < 2) { px(31, 1, P.yl, 2, 5); px(31, 7, P.yl, 2, 2); }
    if (i >= 2) px(47, 10, P.bl, 2, 3);
    if (i >= 4) px(14, 14, P.bl, 2, 3);
  }
  if (id === 'freak') {
    body(px, { ox: -4, eyes: 'scared', arms: 'none', headDrop: [0,2,1,2,0,2][i], tilt: [0,-1,0,1,0,-1][i] * 0.5, mouth: catOpen || 'open' });
    desk(px, i % 2 ? 4 : 0, hc);
    steam(px, 'C');
    if (i < 2) { px(20, 6, P.yl, 3, 1); px(21, 5, P.yl, 1, 3); px(12, 12, P.yl, 2, 2); px(28, 2, P.wh, 2, 2); px(16, 3, P.yl, 1, 2); }
    const pp = [[54,8],[56,16],[52,4],[55,22],[53,12],[57,6]][i];
    px(pp[0], pp[1], P.wh, 4, 3); px(pp[0], pp[1] + 1, P.ln, 3, 1);
    const lp = [[10,34],[14,38],[8,40],[12,32],[10,36],[14,42]][i];
    px(lp[0], lp[1], P.wh, 3, 2);
    if (i % 2) { px(50, 28, P.cr, 2, 2); px(53, 25, P.cr, 2, 2); }
    px(48, 32, P.dk, 3, 1); px(53, 30, P.dk, 2, 1);
    px([38,40,36,42,38,40][i], [8,12,10,14,8,12][i], P.bl, 2, 3);
    px(44, 18, P.bl, 2, 3);
    if (i % 2) { px(60, 20, P.dk, 1, 6); px(60, 30, P.dk, 1, 6); }
    else { px(61, 24, P.dk, 1, 6); px(61, 34, P.dk, 1, 6); }
  }
  if (id === 'break') {
    if (who === 'thot') {
      body(px, { arms: 'chin', eyes: i % 2 ? 'closed' : 'open', blush: true });
      px(29, 20, P.pkD, 6, 6); px(30, 21, '#C8E6F2', 4, 4); px(31, 22, P.sk, 2, 2);
      const dx = [20, 21, 20, 21, 20, 21][i];
      px(dx, 24, P.sk, 3, 3); px(dx, 23, P.pkH, 3, 1);
      if (i >= 3) { px(14, 10, P.yl, 2, 2); px(48, 16, P.yl, 2, 2); px(12, 20, P.yl, 1, 2); }
    } else if (who === 'cat') {
      const up = i % 2;
      body(px, { arms: 'none', eyes: 'closed' });
      px(34, up ? 26 : 28, P.ccrm, 6, 5);
      px(36, up ? 25 : 27, P.ctg, 3, 2);
      if (i >= 3) px(14, 14 - (i % 2) * 2, P.ccrm, 5, 4);
      if (i >= 2) { px(10, 30, P.yl, 2, 2); px(52, 24, P.yl, 2, 2); }
    } else if (who === 'dog') {
      body(px, { arms: 'chin', eyes: 'closed', headDrop: i % 2, tilt: [1,-1,1,-1,1,-1][i] * 0.5 });
      const by = 26 + (i % 2);
      px(24, by, P.wh, 14, 3); px(22, by - 1, P.wh, 3, 5); px(37, by - 1, P.wh, 3, 5);
      if (i % 2) { px(20, 34, P.cr, 2, 2); px(42, 32, P.cr, 2, 2); }
    } else if (who === 'desi') {
      body(px, { arms: 'chin', eyes: i % 2 ? 'closed' : 'open' });
      px(31, 26, P.wh, 6, 4); px(37, 27, P.yl, 1, 2);
      if (i >= 1) px(33, 20, P.cr, 2, 2);
      if (i >= 3) px(35, 15, P.cr, 2, 2);
      if (i >= 4) px(32, 10, P.cr, 3, 2);
    } else {
      const inhale = i < 2;
      body(px, { arms: inhale ? 'chin' : 'down', eyes: inhale ? 'closed' : 'open', brows: 'soft' });
      const mY = who === 'suit' ? 29 : 27;
      if (inhale) { px(38, mY, P.wh, 5, 1); px(43, mY, '#E8955A', 1, 1); }
      if (i >= 1) px(44, mY - 8, P.cr, 2, 2);
      if (i >= 2) px(46, mY - 13, P.cr, 2, 2);
      if (i >= 3) px(43, mY - 17, P.cr, 3, 2);
      if (i >= 4) px(46, mY - 22, P.cr, 3, 3);
      if (i === 5) px(42, mY - 26, P.cr, 2, 2);
    }
  }
  if (id === 'held') {
    const sway = [-1, 0, 1, 0, -1, 0][i];
    const c = { suit: P.su, thot: P.wh, nerd: P.blz, cat: P.cbod }[who];
    px(40 + sway, 3, c, 3, 3); px(39 + sway, 6, c, 4, 4); px(38 + sway, 10, c, 5, 6); px(37 + sway, 16, c, 6, 8); px(36 + sway, 24, c, 7, 6);
    px(41 + sway, 3, P.dk, 1, 2);
    body(px, { tilt: sway, arms: 'down', legs: 'tucked', eyes: 'squint', brows: 'soft', headDrop: i % 2 });
    px(12, 18, P.dk, 2, 1); px(11, 21, P.dk, 2, 1);
    if (i % 3 === 0) px(15, 12, P.bl, 2, 3);
  }
  if (id === 'hop') {
    const press = [0,0,0,3,1,0][i], capT = 48 + press;
    // switch housing under the cap
    px(24, 58, P.gsh, 16, 3); px(28, 56, P.gsh, 8, 2);
    // mechanical keycap
    px(18, capT, '#5E636E', 28, 56 - capT);
    px(18, capT, '#8B95A0', 2, 56 - capT); px(44, capT, '#4A4F58', 2, 56 - capT);
    px(20, capT, '#C8CDD4', 24, 3);
    const oys = [-6, -9, -10, -3, -5, -6][i];
    body(px, { oy: oys, crouch: i === 0 || i === 3, legs: (i === 1 || i === 2) ? 'tucked' : undefined, arms: (i === 1 || i === 2) ? 'half' : 'down', eyes: i === 3 ? 'squint' : 'open' });
    if (i === 3) { px(12, 50, P.yl, 3, 1); px(49, 50, P.yl, 3, 1); px(10, 46, P.dk, 2, 1); px(52, 46, P.dk, 2, 1); }
    if (i === 1 || i === 2) { px(14, 42, P.dk, 1, 3); px(49, 42, P.dk, 1, 3); }
  }
  if (id === 'land') {
    if (i === 0 || i === 1) {
      const ox = i === 0 ? -2 : 2, oy = i === 0 ? -2 : 0, sw = i === 0 ? -2 : 2;
      [10, 6, 3, 1, 0, 0].forEach((n, r) => {
        const s = r < 2 ? sw : 0, x0 = 8 + n + ox + s, x1 = 55 - n + ox + s;
        for (let x = x0; x <= x1; x++) {
          const col = (r === 2 || r === 3) ? ((Math.floor((x - x0) / 5) % 2) ? P.cr : P.nv) : P.nv;
          px(x, r, col, 1, 1);
        }
      });
      const hT = HEADTOP[who] + oy;
      for (let y = 6; y < hT + 2; y++) { const st = y > 9 ? 2 : 0; px(9 + ox + st, y, P.dk, 1, 1); px(54 + ox - st, y, P.dk, 1, 1); }
      body(px, { oy, ox, arms: 'up', legs: 'tucked' });
    }
    if (i === 2) {
      px(20, 5, P.nv, 24, 1);
      [8, 4, 1].forEach((n, r) => { const col = r === 1 ? P.cr : P.nv; for (let x = 18 + n; x <= 45 - n; x++) px(x, r + 2, col, 1, 1); });
      [[20,8],[16,10],[12,12],[9,14]].forEach(p => px(p[0], p[1], P.dk, 2, 1));
      [[42,8],[46,10],[50,12],[53,14]].forEach(p => px(p[0], p[1], P.dk, 2, 1));
      body(px, { oy: -2, arms: 'up' });
    }
    if (i === 3) {
      px(42, 8, P.nv, 12, 4); px(44, 6, P.cr, 8, 2); px(40, 12, P.cr, 6, 2); px(50, 12, P.nv, 4, 2);
      px(48, 14, P.dk, 2, 2); px(46, 18, P.dk, 2, 2);
      body(px, { crouch: true, arms: 'half' });
      [[8,54],[12,56],[6,50],[52,50],[54,56],[56,52]].forEach(p => px(p[0], p[1], P.cr, 2, 2));
    }
    if (i === 4) { body(px, { arms: 'half' }); px(10, 56, P.cr, 2, 2); px(52, 56, P.cr, 2, 2); }
    if (i === 5) body(px, {});
  }
}

export function drawFrame(ctx, who, id, i, cell) { frame(mk(ctx, cell), who, id, i); }
export function drawIdle(ctx, who, blink, cell) { BODIES[who](mk(ctx, cell), { eyes: blink ? 'closed' : 'open' }); }
export function drawHero(ctx, who) {
  const g = ctx.createRadialGradient(256, 70, 10, 256, 70, 130);
  g.addColorStop(0, 'rgba(239,230,216,0.35)'); g.addColorStop(1, 'rgba(239,230,216,0)');
  ctx.fillStyle = g; ctx.fillRect(0, 0, 512, 128);
  BODIES[who](mk(ctx, 2), { oy: 3, ox: 96 });
}

// ---------- weapons (32x32 grid, HD) ----------
export function drawWeapon(ctx, kind, cell) {
  const px = mk(ctx, cell);
  if (kind === 'whip') {
    const c = '#8A5A30', d = '#6B4020', h = '#A87848';
    px(4, 23, '#3A2A18', 6, 5); px(4, 24, '#5E3A20', 6, 1); px(4, 26, '#5E3A20', 6, 1);
    px(3, 22, P.dk, 8, 1); px(3, 28, P.dk, 8, 1);
    px(11, 18, c, 3, 3); px(13, 15, c, 3, 3);
    px(14, 8, c, 8, 2); px(12, 10, c, 3, 2); px(21, 10, c, 3, 2);
    px(11, 12, c, 2, 5); px(23, 12, c, 2, 5);
    px(12, 17, c, 3, 2); px(21, 17, c, 3, 2); px(14, 19, c, 8, 2);
    px(15, 12, d, 6, 1); px(14, 13, d, 2, 3); px(20, 13, d, 2, 3); px(15, 16, d, 6, 1);
    px(15, 9, h, 4, 1); px(12, 11, h, 2, 1);
    px(24, 9, c, 2, 2); px(26, 6, c, 2, 3); px(27, 3, d, 2, 3);
    px(29, 1, '#D8CBB0', 1, 3); px(30, 2, '#D8CBB0', 1, 2);
  }
  if (kind === 'bat') {
    const w = '#C9924A', s = '#A87838', l = '#DCAE6A';
    px(3, 28, P.dk, 4, 2); px(3, 26, '#4E3A24', 4, 2);
    px(6, 23, '#5E4630', 4, 4); px(7, 24, '#6B4A35', 2, 1);
    px(9, 20, w, 5, 4); px(12, 17, w, 6, 4); px(15, 13, w, 7, 5); px(18, 9, w, 8, 5); px(21, 5, w, 9, 5);
    px(23, 4, l, 6, 1); px(20, 8, l, 2, 1); px(17, 12, l, 2, 1); px(14, 16, l, 2, 1);
    px(12, 20, s, 2, 1); px(17, 16, s, 3, 1); px(22, 12, s, 3, 1); px(26, 8, s, 3, 1);
    px(29, 4, s, 2, 5); px(30, 5, '#8A6428', 1, 3);
  }
  if (kind === 'slipper') {
    const c = '#6FA8DC', s = '#4E7FAE', d = '#3D5A80', t = '#8FC0E8';
    px(10, 3, c, 12, 2); px(8, 5, c, 16, 3); px(7, 8, c, 18, 12); px(8, 20, c, 16, 3); px(10, 23, c, 12, 2);
    px(7, 18, s, 18, 2); px(8, 21, s, 16, 2); px(10, 23, s, 12, 2);
    px(10, 4, t, 10, 1); px(9, 6, t, 6, 1);
    px(15, 11, d, 3, 3);
    px(10, 14, d, 5, 2); px(8, 16, d, 3, 2);
    px(17, 14, d, 5, 2); px(21, 16, d, 3, 2);
    px(11, 9, '#5E90C4', 2, 1); px(19, 9, '#5E90C4', 2, 1); px(15, 19, '#5E90C4', 2, 1);
  }
  if (kind === 'gun') {
    const m = '#8B95A0', d = '#6E7680';
    px(5, 10, P.dk, 3, 3);
    px(6, 12, m, 17, 4); px(23, 13, d, 3, 2);
    px(7, 13, '#B8C0C8', 14, 1);
    px(8, 16, d, 9, 4);
    px(13, 20, P.dk, 4, 1); px(13, 23, P.dk, 4, 1); px(16, 21, P.dk, 1, 2);
    px(8, 20, '#6B4A35', 5, 8); px(9, 22, '#5E3A20', 3, 1); px(9, 25, '#5E3A20', 3, 1);
  }
  if (kind === 'nerf') {
    const o = '#F28A38', b = '#4E90D9', y = '#F2C464';
    px(6, 12, o, 14, 6); px(7, 11, y, 12, 1);
    px(20, 12, b, 5, 6);
    px(25, 13, '#E8A860', 5, 4); px(29, 13, b, 2, 4);
    px(8, 18, o, 5, 8); px(9, 20, y, 3, 1);
    px(12, 18, b, 3, 2);
  }
}
// whip crack animation — 6 frames, 32x32 grid
export function drawWhipLash(ctx, f, cell) {
  const px = mk(ctx, cell);
  const c = '#8A5A30', d = '#6B4020';
  px(3, 24, '#3A2A18', 5, 5); px(3, 25, '#5E3A20', 5, 1); px(3, 27, '#5E3A20', 5, 1);
  const paths = [
    [[7,21],[10,17],[13,13],[17,10],[22,9],[26,10]],
    [[7,21],[11,17],[15,13],[19,9],[23,6],[27,4]],
    [[7,21],[12,19],[17,17],[22,15],[26,14],[29,14]],
    [[7,22],[12,22],[17,21],[22,21],[26,22],[29,23]],
    [[7,21],[11,18],[15,15],[19,13],[23,12],[26,13]],
    [[7,21],[10,18],[13,15],[16,13],[19,13],[21,15]]
  ][Math.min(5, f)];
  paths.forEach((p, i) => px(p[0], p[1], i % 2 ? d : c, 2, 2));
  if (f === 2) { px(30, 11, P.yl, 2, 2); }
  if (f === 3) { px(29, 19, P.yl, 2, 2); px(31, 21, P.yl, 1, 2); px(28, 17, P.wh, 1, 1); px(31, 25, P.yl, 1, 1); }
}
export function drawIcon(ctx, kind, cell) {
  const px = mk(ctx, cell);
  if (kind === 'swap') {
    px(3, 3, P.dk, 8, 2); px(10, 2, P.dk, 2, 1); px(10, 5, P.dk, 2, 1); px(12, 3, P.dk, 2, 2);
    px(5, 11, P.dk, 8, 2); px(4, 10, P.dk, 2, 1); px(4, 13, P.dk, 2, 1); px(2, 11, P.dk, 2, 2);
  }
  if (kind === 'weapon') {
    const b = '#8B95A0';
    px(10, 2, b, 2, 2); px(8, 4, b, 2, 2); px(6, 6, b, 2, 2); px(4, 8, b, 2, 2);
    px(11, 3, P.wh, 1, 1); px(9, 5, P.wh, 1, 1); px(7, 7, P.wh, 1, 1);
    px(3, 9, P.br, 4, 2); px(2, 11, P.br, 2, 2); px(5, 11, P.br, 2, 2);
  }
  if (kind === 'info') {
    px(5, 2, P.dk, 6, 2); px(3, 4, P.dk, 2, 6); px(11, 4, P.dk, 2, 6); px(5, 10, P.dk, 6, 2); px(4, 3, P.dk, 1, 1);
    px(7, 4, P.dk, 2, 2); px(7, 7, P.dk, 2, 4); px(7, 12, P.dk, 2, 2);
  }
}
