uniform sampler2D u_tex;
uniform vec2 u_size;
uniform float u_top_r;
uniform float u_bot_r;
// Horizontal source offset in pixels, pixels per point (zero for video),
// light-theme tint, and whether the tab touches the left edge.
uniform vec4 u_mirror;
uniform bool u_joined;
uniform int u_tab_blur;
in vec2 v_uv;
out vec4 frag_color;

// Fold samples at texture edges so blur never bleeds in from the opposite edge.
vec3 tabSample(vec2 uv) {
    return texture(u_tex, 1.0 - abs(mod(uv, 2.0) - 1.0)).rgb;
}

vec3 tabColor(vec2 uv, vec2 texSize) {
    if (u_tab_blur == 0) return tabSample(uv);
    // Soft blur uses one wide band at the top, independent of the output row.
    // Mirror blur keeps the vertical reflection and only softens nearby pixels.
    bool soft = u_tab_blur == 2;
    if (soft) uv.y = 0.94;
    // Pair adjacent texels via linear filtering for a 9x9 binomial kernel.
    // Fixed texel spacing avoids skipping rows at fractional display scales.
    const float offsets[5] = float[5](-28.0/9.0, -4.0/3.0, 0.0, 4.0/3.0, 28.0/9.0);
    vec3 result = vec3(0.0);
    const float weights[5] = float[5](9.0, 84.0, 70.0, 84.0, 9.0);
    for (int j = 0; j < 5; ++j) {
        for (int i = 0; i < 5; ++i) {
            vec2 delta = soft ? (vec2(i, j) - 2.0) * vec2(0.025, 0.03)
                              : vec2(offsets[i], offsets[j]) / texSize;
            result += tabSample(uv + delta) * (weights[i] / 256.0) * (weights[j] / 256.0);
        }
    }
    return result;
}

void main() {
    if (u_mirror.y > 0.0) {
        vec2 px = v_uv * u_size;
        vec2 pt = px / u_mirror.y;
        vec2 size = u_size / u_mirror.y;
        float top = max(0.0, pt.y - size.y + 10.0);
        float bottom = max(0.0, 6.0 - pt.y);
        float inset = 10.0 - sqrt(max(0.0, 100.0 - top * top))
                    + sqrt(max(0.0, 36.0 - bottom * bottom));
        float left = u_mirror.w > 0.5 ? max(6.0, inset) : inset;
        float edge = min(pt.x - left, size.x - pt.x - inset);
        float alpha = smoothstep(-0.5, 0.5, edge * u_mirror.y);
        if (alpha <= 0.0) discard;

        // GL origins are bottom-left. The first row above the seam reads the
        // top row of the video, then walks down, one source pixel per pixel.
        vec2 texSize = vec2(textureSize(u_tex, 0));
        vec2 uv = (px + vec2(u_mirror.x, 0.0)) / texSize;
        uv.y = 1.0 - uv.y;
        vec3 rgb = tabColor(uv, texSize);
        float tint = 0.54 * smoothstep(0.0, 10.0, pt.y);
        rgb = mix(rgb, vec3(u_mirror.z), tint);
        frag_color = vec4(rgb * alpha, alpha);
        return;
    }

    vec2 p = (v_uv - 0.5) * u_size;
    float r = (p.y > 0.0) ? u_top_r : u_bot_r;
    if (u_joined && p.y > 0.0 && p.x < 0.0) r = 0.0;
    vec2 half_size = u_size * 0.5;
    vec2 q = abs(p) - (half_size - vec2(r));
    float dist = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
    float alpha = 1.0 - smoothstep(-0.5, 0.5, dist);
    if (alpha <= 0.001) discard;
    vec3 rgb = texture(u_tex, v_uv).rgb;
    frag_color = vec4(rgb * alpha, alpha);
}
