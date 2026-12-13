use wasm_bindgen::prelude::wasm_bindgen;
use web_sys::CanvasRenderingContext2d;

#[wasm_bindgen(inline_js = "
const colorCache = new Map();
function getRgbaString(r, g, b, a) {
    const qA = Math.round(Math.max(0, Math.min(1, a)) * 255);
    const key = ((r << 24) | (g << 16) | (b << 8) | qA) >>> 0;
    let str = colorCache.get(key);
    if (!str) {
        str = qA >= 255 ? `rgb(${r},${g},${b})` : `rgba(${r},${g},${b},${a})`;
        colorCache.set(key, str);
        if (colorCache.size > 4096) {
            let evicted = 0;
            for (const k of colorCache.keys()) {
                colorCache.delete(k);
                if (++evicted >= 512) break;
            }
        }
    }
    return str;
}

const MAX_MATERIAL_CACHE = 128;
const materialCache = new Map();
export function clear_material_cache() {
    for (const entry of materialCache.values()) {
        entry.canvas.width = 0;
        entry.canvas.height = 0;
    }
    materialCache.clear();
}

function renderMaterialSurface(
    ctx,
    x,
    y,
    w,
    h,
    r,
    trans,
    ior,
    rough,
    metal,
    spec,
    sss,
    sss_rad,
    is_sunken,
    stroke_w,
    fR,
    fG,
    fB,
    fA,
    sR,
    sG,
    sB,
    sA
) {
    if (is_sunken) {
        // ─── SUNKEN FROSTED INPUT WELL (TEXT BOX) ─────────────────
        drawRoundRectPath(ctx, x, y, w, h, r);
        const wellAlpha = Math.max(0.55, fA);
        ctx.fillStyle = getRgbaString(Math.round(fR * 0.45), Math.round(fG * 0.48), Math.round(fB * 0.60), wellAlpha);
        ctx.fill();

        ctx.fillStyle = 'rgba(255, 255, 255, 0.035)';
        ctx.fill();

        ctx.save();
        drawRoundRectPath(ctx, x, y, w, h, r);
        ctx.clip();

        const shadowGrad = ctx.createLinearGradient(x, y, x + 8, y + 14);
        shadowGrad.addColorStop(0.0, 'rgba(0, 0, 0, 0.58)');
        shadowGrad.addColorStop(0.5, 'rgba(0, 0, 0, 0.18)');
        shadowGrad.addColorStop(1.0, 'rgba(0, 0, 0, 0.0)');
        ctx.fillStyle = shadowGrad;
        ctx.fillRect(x, y, w, h);

        const topLipCrease = ctx.createLinearGradient(x, y, x, y + 4.5);
        topLipCrease.addColorStop(0.0, 'rgba(0, 0, 0, 0.45)');
        topLipCrease.addColorStop(1.0, 'rgba(0, 0, 0, 0.0)');
        ctx.fillStyle = topLipCrease;
        ctx.fillRect(x, y, w, h);

        const botLip = ctx.createLinearGradient(x + w - 7, y + h - 7, x + w, y + h);
        botLip.addColorStop(0.0, 'rgba(255, 255, 255, 0.0)');
        botLip.addColorStop(1.0, `rgba(255, 255, 255, ${0.28 * Math.max(0.4, spec)})`);
        ctx.fillStyle = botLip;
        ctx.fillRect(x, y, w, h);

        ctx.restore();

        if (stroke_w > 0.0 && sA > 0.0) {
            ctx.strokeStyle = getRgbaString(sR, sG, sB, sA);
            ctx.lineWidth = stroke_w;
            drawRoundRectPath(ctx, x, y, w, h, r);
            ctx.stroke();
        }
    } else {
        // ─── EMBOSSED / PHYSICAL BUTTON SURFACE ────────────────────
        ctx.shadowColor = 'rgba(0, 0, 0, 0.32)';
        ctx.shadowBlur = 14;
        ctx.shadowOffsetX = 0;
        ctx.shadowOffsetY = 6;

        drawRoundRectPath(ctx, x, y, w, h, r);
        if (trans > 0.3) {
            ctx.fillStyle = getRgbaString(fR, fG, fB, Math.max(0.18, fA * (1.0 - trans * 0.72)));
            ctx.fill();
        } else if (metal > 0.4) {
            const mGrad = ctx.createLinearGradient(x, y, x, y + h);
            mGrad.addColorStop(0.0, `rgba(${Math.min(255, fR + 60)}, ${Math.min(255, fG + 60)}, ${Math.min(255, fB + 70)}, ${fA})`);
            mGrad.addColorStop(0.48, getRgbaString(fR, fG, fB, fA));
            mGrad.addColorStop(0.52, `rgba(${Math.round(fR * 0.7)}, ${Math.round(fG * 0.7)}, ${Math.round(fB * 0.75)}, ${fA})`);
            mGrad.addColorStop(1.0, `rgba(${Math.min(255, fR + 30)}, ${Math.min(255, fG + 35)}, ${Math.min(255, fB + 45)}, ${fA})`);
            ctx.fillStyle = mGrad;
            ctx.fill();
        } else {
            const dGrad = ctx.createLinearGradient(x, y, x, y + h);
            dGrad.addColorStop(0.0, `rgba(${Math.min(255, fR + 35)}, ${Math.min(255, fG + 35)}, ${Math.min(255, fB + 40)}, ${fA})`);
            dGrad.addColorStop(0.5, getRgbaString(fR, fG, fB, fA));
            dGrad.addColorStop(1.0, `rgba(${Math.round(fR * 0.75)}, ${Math.round(fG * 0.75)}, ${Math.round(fB * 0.80)}, ${fA})`);
            ctx.fillStyle = dGrad;
            ctx.fill();
        }

        ctx.shadowColor = 'rgba(0, 0, 0, 0)';
        ctx.shadowBlur = 0;
        ctx.shadowOffsetX = 0;
        ctx.shadowOffsetY = 0;

        ctx.save();
        drawRoundRectPath(ctx, x, y, w, h, r);
        ctx.clip();

        const specGrad = ctx.createLinearGradient(x, y, x + w * 0.9, y + h * 0.9);
        specGrad.addColorStop(0.0, `rgba(255, 255, 255, ${0.40 * spec * (1.0 - rough * 0.4)})`);
        specGrad.addColorStop(0.35, 'rgba(255, 255, 255, 0.05)');
        specGrad.addColorStop(0.85, 'rgba(0, 0, 0, 0.12)');
        specGrad.addColorStop(1.0, 'rgba(255, 255, 255, 0.14)');
        ctx.fillStyle = specGrad;
        ctx.fillRect(x, y, w, h);

        const topCatch = ctx.createLinearGradient(x, y, x, y + 2.5);
        topCatch.addColorStop(0.0, `rgba(255, 255, 255, ${0.45 * spec})`);
        topCatch.addColorStop(1.0, 'rgba(255, 255, 255, 0.0)');
        ctx.fillStyle = topCatch;
        ctx.fillRect(x, y, w, 2.5);

        ctx.restore();

        if (stroke_w > 0.0 && sA > 0.0) {
            ctx.strokeStyle = getRgbaString(sR, sG, sB, sA);
            ctx.lineWidth = stroke_w;
            drawRoundRectPath(ctx, x, y, w, h, r);
            ctx.stroke();
        }
    }
}

function drawRoundRectPath(ctx, x, y, w, h, r) {
    ctx.beginPath();
    const safeW = Math.max(0, w || 0);
    const safeH = Math.max(0, h || 0);
    const radius = Math.max(0, Math.min(r || 0, Math.min(safeW, safeH) / 2));
    if (typeof ctx.roundRect === 'function') {
        ctx.roundRect(x, y, safeW, safeH, radius);
    } else {
        ctx.moveTo(x + radius, y);
        ctx.lineTo(x + safeW - radius, y);
        ctx.quadraticCurveTo(x + safeW, y, x + safeW, y + radius);
        ctx.lineTo(x + safeW, y + safeH - radius);
        ctx.quadraticCurveTo(x + safeW, y + safeH, x + safeW - radius, y + safeH);
        ctx.lineTo(x + radius, y + safeH);
        ctx.quadraticCurveTo(x, y + safeH, x, y + safeH - radius);
        ctx.lineTo(x, y + radius);
        ctx.quadraticCurveTo(x, y, x + radius, y);
        ctx.closePath();
    }
}

export function execute_commands(ctx, commands, strings, values, dpr = 1) {
    const f32 = commands;
    const command_len = commands.length;

    let i = 0;
    let fillR = -1, fillG = -1, fillB = -1, fillA = -1;
    let strokeR = -1, strokeG = -1, strokeB = -1, strokeA = -1;
    let shadowR = -1, shadowG = -1, shadowB = -1, shadowA = -1;
    let curLineWidth = -1;
    let curGlobalAlpha = -1;
    let curShadowBlur = -1;
    let curShadowOffsetX = NaN;
    let curShadowOffsetY = NaN;
    let curFontId = -1;
    let curAlignId = -1;
    let curBaselineId = -1;
    let curLineCapId = -1;
    let curLineJoinId = -1;
    let curCompositeOpId = -1;

    while (i < command_len) {
        const cmd = f32[i++];
        switch (cmd) {
            case 0: ctx.save(); break;
            case 1: {
                ctx.restore();
                fillR = -1; strokeR = -1; shadowR = -1;
                curLineWidth = -1; curGlobalAlpha = -1;
                curShadowBlur = -1; curShadowOffsetX = NaN; curShadowOffsetY = NaN;
                curFontId = -1; curAlignId = -1; curBaselineId = -1;
                curLineCapId = -1; curLineJoinId = -1; curCompositeOpId = -1;
                break;
            }
            case 2: ctx.translate(f32[i++], f32[i++]); break;
            case 3: ctx.rotate(f32[i++]); break;
            case 4: ctx.scale(f32[i++], f32[i++]); break;
            case 5: ctx.beginPath(); break;
            case 6: ctx.closePath(); break;
            case 7: ctx.moveTo(f32[i++], f32[i++]); break;
            case 8: ctx.lineTo(f32[i++], f32[i++]); break;
            case 9: ctx.arcTo(f32[i++], f32[i++], f32[i++], f32[i++], f32[i++]); break;
            case 10: ctx.quadraticCurveTo(f32[i++], f32[i++], f32[i++], f32[i++]); break;
            case 11: ctx.bezierCurveTo(f32[i++], f32[i++], f32[i++], f32[i++], f32[i++], f32[i++]); break;
            case 12: ctx.rect(f32[i++], f32[i++], f32[i++], f32[i++]); break;
            case 13: ctx.arc(f32[i++], f32[i++], f32[i++], f32[i++], f32[i++], f32[i++] !== 0); break;
            case 14: ctx.fill(); break;
            case 15: ctx.stroke(); break;
            case 16: {
                const r = Math.round(f32[i++] * 255);
                const g = Math.round(f32[i++] * 255);
                const b = Math.round(f32[i++] * 255);
                const a = f32[i++];
                if (r !== fillR || g !== fillG || b !== fillB || a !== fillA) {
                    fillR = r; fillG = g; fillB = b; fillA = a;
                    ctx.fillStyle = getRgbaString(r, g, b, a);
                }
                break;
            }
            case 17: {
                const r = Math.round(f32[i++] * 255);
                const g = Math.round(f32[i++] * 255);
                const b = Math.round(f32[i++] * 255);
                const a = f32[i++];
                if (r !== strokeR || g !== strokeG || b !== strokeB || a !== strokeA) {
                    strokeR = r; strokeG = g; strokeB = b; strokeA = a;
                    ctx.strokeStyle = getRgbaString(r, g, b, a);
                }
                break;
            }
            case 18: {
                const lw = f32[i++];
                if (lw !== curLineWidth) {
                    curLineWidth = lw;
                    ctx.lineWidth = lw;
                }
                break;
            }
            case 19: {
                const ga = f32[i++];
                if (ga !== curGlobalAlpha) {
                    curGlobalAlpha = ga;
                    ctx.globalAlpha = ga;
                }
                break;
            }
            case 20: {
                const font_id = f32[i++];
                if (font_id !== curFontId) {
                    curFontId = font_id;
                    ctx.font = strings[font_id];
                }
                break;
            }
            case 21: {
                const align_id = f32[i++];
                if (align_id !== curAlignId) {
                    curAlignId = align_id;
                    ctx.textAlign = strings[align_id];
                }
                break;
            }
            case 22: {
                const baseline_id = f32[i++];
                if (baseline_id !== curBaselineId) {
                    curBaselineId = baseline_id;
                    ctx.textBaseline = strings[baseline_id];
                }
                break;
            }
            case 23: {
                const text = strings[f32[i++]];
                const x = f32[i++];
                const y = f32[i++];
                ctx.fillText(text, x, y);
                break;
            }
            case 25: ctx.setTransform(dpr, 0, 0, dpr, 0, 0); break;
            case 26: ctx.fillRect(f32[i++], f32[i++], f32[i++], f32[i++]); break;
            case 27: {
                const blur = f32[i++];
                if (blur !== curShadowBlur) {
                    curShadowBlur = blur;
                    ctx.shadowBlur = blur;
                }
                break;
            }
            case 28: {
                const r = Math.round(f32[i++] * 255);
                const g = Math.round(f32[i++] * 255);
                const b = Math.round(f32[i++] * 255);
                const a = f32[i++];
                if (r !== shadowR || g !== shadowG || b !== shadowB || a !== shadowA) {
                    shadowR = r; shadowG = g; shadowB = b; shadowA = a;
                    ctx.shadowColor = getRgbaString(r, g, b, a);
                }
                break;
            }
            case 29: {
                const ox = f32[i++];
                if (ox !== curShadowOffsetX) {
                    curShadowOffsetX = ox;
                    ctx.shadowOffsetX = ox;
                }
                break;
            }
            case 30: {
                const oy = f32[i++];
                if (oy !== curShadowOffsetY) {
                    curShadowOffsetY = oy;
                    ctx.shadowOffsetY = oy;
                }
                break;
            }
            case 31: ctx.strokeRect(f32[i++], f32[i++], f32[i++], f32[i++]); break;
            case 32: ctx.ellipse(f32[i++], f32[i++], f32[i++], f32[i++], f32[i++], f32[i++], f32[i++], f32[i++] !== 0); break;
            case 24: {
                const val_id = f32[i++];
                const img = values[val_id];
                ctx.drawImage(img, f32[i++], f32[i++], f32[i++], f32[i++], f32[i++], f32[i++], f32[i++], f32[i++]);
                break;
            }
            case 33: {
                ctx.setTransform(
                    f32[i++] * dpr,
                    f32[i++] * dpr,
                    f32[i++] * dpr,
                    f32[i++] * dpr,
                    f32[i++] * dpr,
                    f32[i++] * dpr
                );
                break;
            }
            case 34: {
                const x = f32[i++];
                const y = f32[i++];
                const w = f32[i++];
                const h = f32[i++];
                const r = f32[i++];
                drawRoundRectPath(ctx, x, y, w, h, r);
                break;
            }
            case 36: {
                ctx.transform(f32[i++], f32[i++], f32[i++], f32[i++], f32[i++], f32[i++]);
                break;
            }
            case 35: {
                const x = f32[i++];
                const y = f32[i++];
                const w = f32[i++];
                const h = f32[i++];
                const r = f32[i++];
                const trans = f32[i++];
                const ior = f32[i++];
                const rough = f32[i++];
                const metal = f32[i++];
                const spec = f32[i++];
                const sss = f32[i++];
                const sss_rad = f32[i++];
                const surfaceMode = Math.round(f32[i++]);
                const is_sunken = surfaceMode === 1;
                const stroke_w = f32[i++];
                const fR = Math.round(f32[i++] * 255);
                const fG = Math.round(f32[i++] * 255);
                const fB = Math.round(f32[i++] * 255);
                const fA = f32[i++];
                const sR = Math.round(f32[i++] * 255);
                const sG = Math.round(f32[i++] * 255);
                const sB = Math.round(f32[i++] * 255);
                const sA = f32[i++];

                if (typeof OffscreenCanvas !== 'undefined' && w > 0 && h > 0 && w <= 2048 && h <= 2048) {
                    const matKey = [
                        Math.round(w * 4),
                        Math.round(h * 4),
                        Math.round(r * 4),
                        Math.round(trans * 255),
                        Math.round(ior * 100),
                        Math.round(rough * 255),
                        Math.round(metal * 255),
                        Math.round(spec * 255),
                        Math.round(sss * 255),
                        Math.round(sss_rad * 10),
                        surfaceMode,
                        Math.round(stroke_w * 4),
                        fR, fG, fB, Math.round(fA * 255),
                        sR, sG, sB, Math.round(sA * 255),
                        Math.round(dpr * 100),
                    ].join('|');

                    let entry = materialCache.get(matKey);
                    if (entry) {
                        materialCache.delete(matKey);
                        materialCache.set(matKey, entry);
                    } else {
                        const pad = is_sunken ? Math.ceil(stroke_w * 0.5) + 2 : Math.max(28, Math.ceil(stroke_w) + 22);
                        const cw = Math.max(1, Math.ceil((w + pad * 2) * dpr));
                        const ch = Math.max(1, Math.ceil((h + pad * 2) * dpr));
                        const off = new OffscreenCanvas(cw, ch);
                        const offCtx = off.getContext('2d');
                        if (offCtx) {
                            offCtx.setTransform(dpr, 0, 0, dpr, 0, 0);
                            renderMaterialSurface(
                                offCtx,
                                pad,
                                pad,
                                w,
                                h,
                                r,
                                trans,
                                ior,
                                rough,
                                metal,
                                spec,
                                sss,
                                sss_rad,
                                is_sunken,
                                stroke_w,
                                fR, fG, fB, fA,
                                sR, sG, sB, sA
                            );
                            if (materialCache.size >= MAX_MATERIAL_CACHE) {
                                const oldestKey = materialCache.keys().next().value;
                                if (oldestKey !== undefined) {
                                    const old = materialCache.get(oldestKey);
                                    if (old) {
                                        old.canvas.width = 0;
                                        old.canvas.height = 0;
                                    }
                                    materialCache.delete(oldestKey);
                                }
                            }
                            entry = {
                                canvas: off,
                                pad,
                                cw,
                                ch,
                                cssW: cw / dpr,
                                cssH: ch / dpr,
                            };
                            materialCache.set(matKey, entry);
                        }
                    }

                    if (entry) {
                        ctx.drawImage(
                            entry.canvas,
                            0,
                            0,
                            entry.cw,
                            entry.ch,
                            x - entry.pad,
                            y - entry.pad,
                            entry.cssW,
                            entry.cssH
                        );
                        break;
                    }
                }

                ctx.save();
                renderMaterialSurface(
                    ctx,
                    x,
                    y,
                    w,
                    h,
                    r,
                    trans,
                    ior,
                    rough,
                    metal,
                    spec,
                    sss,
                    sss_rad,
                    is_sunken,
                    stroke_w,
                    fR, fG, fB, fA,
                    sR, sG, sB, sA
                );
                ctx.restore();
                fillR = -1; strokeR = -1; shadowR = -1;
                curLineWidth = -1; curGlobalAlpha = -1;
                curShadowBlur = -1; curShadowOffsetX = NaN; curShadowOffsetY = NaN;
                curFontId = -1; curAlignId = -1; curBaselineId = -1;
                curLineCapId = -1; curLineJoinId = -1; curCompositeOpId = -1;
                break;
            }
            case 37: ctx.clip(); break;
            case 38: {
                const cap_id = f32[i++];
                if (cap_id !== curLineCapId) {
                    curLineCapId = cap_id;
                    ctx.lineCap = strings[cap_id];
                }
                break;
            }
            case 39: {
                const join_id = f32[i++];
                if (join_id !== curLineJoinId) {
                    curLineJoinId = join_id;
                    ctx.lineJoin = strings[join_id];
                }
                break;
            }
            case 40: {
                const count = Math.max(0, Math.round(f32[i++]));
                const dash = new Array(count);
                for (let d = 0; d < count; d++) {
                    dash[d] = f32[i++];
                }
                ctx.setLineDash(dash);
                break;
            }
            case 41: {
                const op_id = f32[i++];
                if (op_id !== curCompositeOpId) {
                    curCompositeOpId = op_id;
                    ctx.globalCompositeOperation = strings[op_id];
                }
                break;
            }
            case 42: {
                const x0 = f32[i++], y0 = f32[i++], x1 = f32[i++], y1 = f32[i++];
                const count = Math.max(0, Math.round(f32[i++]));
                const g = ctx.createLinearGradient(x0, y0, x1, y1);
                for (let s = 0; s < count; s++) {
                    const off = f32[i++];
                    const r = Math.round(f32[i++] * 255);
                    const gr = Math.round(f32[i++] * 255);
                    const b = Math.round(f32[i++] * 255);
                    const a = f32[i++];
                    g.addColorStop(Math.max(0, Math.min(1, off)), getRgbaString(r, gr, b, a));
                }
                ctx.fillStyle = g;
                fillR = -1;
                break;
            }
            case 43: {
                const x0 = f32[i++], y0 = f32[i++], r0 = f32[i++];
                const x1 = f32[i++], y1 = f32[i++], r1 = f32[i++];
                const count = Math.max(0, Math.round(f32[i++]));
                const g = ctx.createRadialGradient(x0, y0, r0, x1, y1, Math.max(0.0001, r1));
                for (let s = 0; s < count; s++) {
                    const off = f32[i++];
                    const r = Math.round(f32[i++] * 255);
                    const gr = Math.round(f32[i++] * 255);
                    const b = Math.round(f32[i++] * 255);
                    const a = f32[i++];
                    g.addColorStop(Math.max(0, Math.min(1, off)), getRgbaString(r, gr, b, a));
                }
                ctx.fillStyle = g;
                fillR = -1;
                break;
            }
        }
    }
}

export function execute_commands_offscreen(ctx, commands, strings, values, dpr = 1) {
    execute_commands(ctx, commands, strings, values, dpr);
}
")]
unsafe extern "C" {
    pub fn clear_material_cache();
    pub fn execute_commands(
        ctx: &CanvasRenderingContext2d,
        commands: &[f32],
        strings: &js_sys::Array,
        values: &js_sys::Array,
        dpr: f32,
    );
    pub fn execute_commands_offscreen(
        ctx: &web_sys::OffscreenCanvasRenderingContext2d,
        commands: &[f32],
        strings: &js_sys::Array,
        values: &js_sys::Array,
        dpr: f32,
    );
}
