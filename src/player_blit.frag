uniform sampler2D u_tex;
uniform vec2 u_size;
uniform float u_top_r;
uniform float u_bot_r;
// Horizontal source offset in pixels, pixels per point (zero for video),
// light-theme tint, and whether the tab touches the left edge.
uniform vec4 u_mirror;
uniform bool u_joined;
in vec2 v_uv;
out vec4 frag_color;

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
        vec2 source = (px + vec2(u_mirror.x, 0.0)) / vec2(textureSize(u_tex, 0));
        vec2 uv = abs(mod(source, 2.0) - 1.0);
        uv.x = 1.0 - uv.x;
        vec3 rgb = texture(u_tex, uv).rgb;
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
