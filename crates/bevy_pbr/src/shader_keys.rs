use super::ShaderDefVal;
pub(super) fn canonical(path: &str, defs: &mut Vec<ShaderDefVal>) {
    // Only built-in programs. Material extensions can read additional flags.
    let has = |flag: &str| {
        defs.iter()
            .any(|d| matches!(d,ShaderDefVal::Bool(k,true) if k==flag))
    };
    match path {
    // The prepass already supplied the normal. Without tangents the
    // normal-map flag still affects double-sided orientation.
    "bevy_pbr/render/pbr.wesl" if has("LOAD_PREPASS_NORMALS") && has("VERTEX_TANGENTS") =>
       defs.retain(|d|!matches!(d,ShaderDefVal::Bool(k,_) if k=="STANDARD_MATERIAL_NORMAL_MAP")),
    // Compressed attributes are unpacked by the vertex stage. A depth-only
    // fragment shader has no normal output and still needs alpha discard.
    "bevy_pbr/render/pbr_prepass.wesl" if has("DEPTH_PREPASS") && !has("NORMAL_PREPASS") && !has("DEFERRED_PREPASS") =>
       defs.retain(|d|!matches!(d,ShaderDefVal::Bool(k,_) if matches!(&**k,"VERTEX_POSITIONS_COMPRESSED"|"VERTEX_UVS_A_COMPRESSED"|"STANDARD_MATERIAL_NORMAL_MAP"))),
    "bevy_pbr/prepass/prepass.wesl" if has("DEPTH_PREPASS") && !has("NORMAL_PREPASS") && !has("DEFERRED_PREPASS") =>
       defs.retain(|d|!matches!(d,ShaderDefVal::Bool(k,_) if k=="MAY_DISCARD")),
    _=>{}
 }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prepass_controls_normal_mapping() {
        let normal = "STANDARD_MATERIAL_NORMAL_MAP";
        let key = |p: &str, s: &[&'static str]| {
            let mut v = s
                .iter()
                .map(|&x| ShaderDefVal::Bool(x.into(), true))
                .collect();
            canonical(p, &mut v);
            v
        };
        let p = "bevy_pbr/render/pbr.wesl";
        let a = ["LOAD_PREPASS_NORMALS", "VERTEX_TANGENTS"];
        assert_eq!(key(p, &a), key(p, &[a[0], a[1], normal]));
        assert_ne!(key(p, &[a[0]]), key(p, &[a[0], normal]));
        assert_ne!(key(p, &[a[1]]), key(p, &[a[1], normal]));
        assert_ne!(key("custom", &a), key("custom", &[a[0], a[1], normal]));
        let p = "bevy_pbr/render/pbr_prepass.wesl";
        assert_ne!(
            key(p, &["NORMAL_PREPASS"]),
            key(p, &["NORMAL_PREPASS", normal])
        );
        assert_eq!(
            key(p, &["DEPTH_PREPASS"]),
            key(
                p,
                &[
                    "DEPTH_PREPASS",
                    normal,
                    "VERTEX_POSITIONS_COMPRESSED",
                    "VERTEX_UVS_A_COMPRESSED"
                ]
            )
        );
        assert_ne!(
            key(p, &["DEPTH_PREPASS"]),
            key(p, &["DEPTH_PREPASS", "VERTEX_COLORS"])
        );
    }
}
