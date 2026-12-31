import package::atmosphere::{
    bindings::{view, settings},
    bruneton_functions::sample_transmittance_lut_segment,
    functions::{
        sample_transmittance_lut,
        sample_sky_view_lut, direction_world_to_atmosphere,
        uv_to_ray_direction, uv_to_ndc, sample_aerial_view_lut,
        sample_sun_radiance, ndc_to_camera_dist, raymarch_atmosphere, 
        get_view_position, max_atmosphere_distance
    },
};

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@if(DUAL_SOURCE_BLENDING)
enable dual_source_blending;

@group(0) @binding(14) var edge_mask: texture_2d<f32>;

@if(MULTISAMPLED)
@group(0) @binding(13) var depth_texture: texture_depth_multisampled_2d;
@else
@group(0) @binding(13) var depth_texture: texture_depth_2d;

struct RenderSkyOutput {
    @if(DUAL_SOURCE_BLENDING)
    @location(0) @blend_src(0) inscattering: vec4<f32>,
    @if(DUAL_SOURCE_BLENDING)
    @location(0) @blend_src(1) transmittance: vec4<f32>,
    @else
    @location(0) inscattering: vec4<f32>,
}

/// How near a place lies to where the scene ends: 0 from `edge_width` on, 1 there.
fn edge_nearness(place: vec2<f32>) -> f32 {
    let at = (place - settings.edge_origin) / settings.edge_texel;
    let size = vec2<i32>(textureDimensions(edge_mask));
    let here = vec2<i32>(floor(at));
    if any(here < vec2(0)) || any(here >= size) {
        return 0.0;
    }
    let known = textureLoad(edge_mask, here, 0).r;
    if known == 1.0 {
        return 0.0;
    }
    if known == 0.0 {
        return 1.0;
    }
    let span = vec2<i32>(ceil(settings.edge_width / settings.edge_texel));
    var nearest = settings.edge_width;
    for (var y = max(here.y - span.y, 0); y <= min(here.y + span.y, size.y - 1); y++) {
        for (var x = max(here.x - span.x, 0); x <= min(here.x + span.x, size.x - 1); x++) {
            if textureLoad(edge_mask, vec2(x, y), 0).r == 0.0 {
                let corner = vec2<f32>(vec2(x, y));
                nearest = min(nearest, length((at - clamp(at, corner, corner + 1.0)) * settings.edge_texel));
            }
        }
    }
    return 1.0 - nearest / settings.edge_width;
}

/// How much of a surface the haze at the edge hides, at a distance from the camera. The haze is in the
/// air between, so what is close shows for longer, and far off a strip of land is faint all over.
fn edge_haze(place: vec2<f32>, distance: f32) -> f32 {
    let hidden = pow(edge_nearness(place), 3.0 / (1.0 + distance / 2000.0) + 60.0 / max(distance, 0.1));
    // Whoever goes past the end still sees themselves.
    return hidden * smoothstep(5.0, 40.0, distance);
}

@fragment
fn main(in: FullscreenVertexOutput) -> RenderSkyOutput {
    let depth = textureLoad(depth_texture, vec2<i32>(in.position.xy), 0);

    let ray_dir_ws = uv_to_ray_direction(in.uv);
    let world_pos = get_view_position();
    let r = length(world_pos);
    let up = normalize(world_pos);
    let mu = dot(ray_dir_ws, up);
    let max_samples = settings.sky_max_samples;
    let should_raymarch = settings.rendering_method == 1u;

    var transmittance: vec3<f32>;
    var inscattering: vec3<f32>;

    let sun_radiance = sample_sun_radiance(ray_dir_ws);

    if depth == 0.0 {
        let ray_dir_as = direction_world_to_atmosphere(ray_dir_ws);
        transmittance = sample_transmittance_lut(r, mu);
        inscattering = sample_sky_view_lut(r, ray_dir_as);
        if should_raymarch {
            let t_max = max_atmosphere_distance(r, mu);
            let result = raymarch_atmosphere(world_pos, ray_dir_ws, t_max, max_samples, in.uv, true);
            inscattering = result.inscattering;
            transmittance = result.transmittance;
        }
        inscattering += sun_radiance * transmittance;
    } else {
        let t = ndc_to_camera_dist(vec3(uv_to_ndc(in.uv), depth));
        inscattering = sample_aerial_view_lut(in.uv, t);
        transmittance = sample_transmittance_lut_segment(r, mu, t);
        if should_raymarch {
            let result = raymarch_atmosphere(world_pos, ray_dir_ws, t, max_samples, in.uv, false);
            inscattering = result.inscattering;
            transmittance = result.transmittance;
        }
    }

    if settings.edge_width > 0.0 {
        var haze = 0.0;
        if depth == 0.0 {
            haze = f32(ray_dir_ws.y < 0.0);
        } else {
            let t = ndc_to_camera_dist(vec3(uv_to_ndc(in.uv), depth));
            haze = edge_haze((view.world_position + ray_dir_ws * t).xz, t);
        }
        if haze > 0.0 {
            // The horizon in the same direction. What stands above it and is all but gone takes the sky behind
            // it instead, or its outline would stay.
            let level = normalize(vec3(ray_dir_ws.x, max(ray_dir_ws.y, 0.0) * haze + 1e-4, ray_dir_ws.z));
            let horizon = sample_sky_view_lut(r, direction_world_to_atmosphere(level));
            inscattering = mix(inscattering, horizon, haze);
            transmittance *= 1.0 - haze;
        }
    }

    // exposure compensation
    inscattering *= view.exposure;
    // The sun's disc is brighter than the picture's 16 bits and the bloom's 10 hold. Some chips store that as
    // infinity, and the sun turns black.
    inscattering = min(inscattering, vec3(64512.0));
    
    @if(DUAL_SOURCE_BLENDING)
    return RenderSkyOutput(vec4(inscattering, 0.0), vec4(transmittance, 1.0));
    @if(!DUAL_SOURCE_BLENDING)
    let mean_transmittance = (transmittance.r + transmittance.g + transmittance.b) / 3.0;
    @if(!DUAL_SOURCE_BLENDING)
    return RenderSkyOutput(vec4(inscattering, mean_transmittance));
    
}
