// The two stages of a `PipelinePair`'s `turned_clip` pipeline (ui.rs):
// quads under a clip that is inside a turned box. This text comes after
// ui.wgsl's, with ui.wgsl's `vs_main` as the function `place` and its
// `fs_main` as the function `shade` (ui.rs `turned_clip_shader`).
//
// Needed because a scissor has screen-straight sides, and a clip inside
// a turned box has to cut along the turned ones.
//
// Such a quad carries the clip in its mask slot (`Quad.wedge`): the
// clip's center x and y and its half width, in the turned box's own
// axes (device px, before the turn), and its half height as
// -2 - half height (ui.rs `TurnedClip::mask`).

@vertex
fn vs_turned_clip(@builtin(vertex_index) vi: u32, q: Quad) -> VsOut {
    var out = place(vi, q);
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    // The corner before the turn, measured from the clip's center. It
    // changes evenly across the quad, so each pixel reads how far it is
    // from that center along the clip's own sides.
    let unturned = q.rect.xy + corners[vi] * q.rect.zw;
    out.wedge = vec4<f32>(unturned - q.wedge.xy, q.wedge.z, q.wedge.w);
    return out;
}

@fragment
fn fs_turned_clip(in: VsOut) -> @location(0) vec4<f32> {
    let half = vec2<f32>(in.wedge.z, -2.0 - in.wedge.w);
    let inside = half - abs(in.wedge.xy);
    // A ramp one pixel wide across each side, as a box's rim has: a
    // turned side cut by whole pixels would show as a staircase.
    let cover = clamp(min(inside.x, inside.y) + 0.5, 0.0, 1.0);
    if (cover <= 0.0) {
        discard;
    }
    // `shade` reads the mask slot as "no wedge": its fourth number is
    // under zero.
    return shade(in) * cover;
}
