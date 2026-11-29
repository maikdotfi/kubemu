//! OCI and Docker v2 manifests, indexes and image configs, and choosing the
//! host's manifest from a multi-arch index. Core logic: no I/O.

use serde_json::Value;

use crate::digest::Digest;

pub const OCI_INDEX: &str = "application/vnd.oci.image.index.v1+json";
pub const OCI_MANIFEST: &str = "application/vnd.oci.image.manifest.v1+json";
pub const DOCKER_LIST: &str = "application/vnd.docker.distribution.manifest.list.v2+json";
pub const DOCKER_MANIFEST: &str = "application/vnd.docker.distribution.manifest.v2+json";

/// The `Accept` header for manifest requests: every type the store reads.
pub const ACCEPT: &str = "application/vnd.oci.image.index.v1+json, \
     application/vnd.docker.distribution.manifest.list.v2+json, \
     application/vnd.oci.image.manifest.v1+json, \
     application/vnd.docker.distribution.manifest.v2+json";

/// Manifests and configs larger than this are refused (containerd's limit).
pub const MAX_MANIFEST_BYTES: u64 = 4 << 20;

const LAYER_TYPES: &[&str] = &[
    "application/vnd.oci.image.layer.v1.tar",
    "application/vnd.oci.image.layer.v1.tar+gzip",
    "application/vnd.oci.image.layer.v1.tar+zstd",
    "application/vnd.docker.image.rootfs.diff.tar.gzip",
];
const FOREIGN_LAYER_TYPES: &[&str] = &[
    "application/vnd.oci.image.layer.nondistributable.v1.tar",
    "application/vnd.oci.image.layer.nondistributable.v1.tar+gzip",
    "application/vnd.oci.image.layer.nondistributable.v1.tar+zstd",
    "application/vnd.docker.image.rootfs.foreign.diff.tar.gzip",
];
const CONFIG_TYPES: &[&str] = &[
    "application/vnd.oci.image.config.v1+json",
    "application/vnd.docker.container.image.v1+json",
];

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Platform {
    pub os: String,
    pub architecture: String,
    pub variant: Option<String>,
}

impl Platform {
    pub fn new(os: &str, architecture: &str, variant: Option<&str>) -> Self {
        Self {
            os: os.to_owned(),
            architecture: architecture.to_owned(),
            variant: variant.map(str::to_owned),
        }
    }

    /// The platform kubemu runs on, in OCI (GOARCH) names.
    pub fn host() -> Self {
        let (arch, variant) = match std::env::consts::ARCH {
            "x86_64" => ("amd64", None),
            "aarch64" => ("arm64", None),
            "arm" => ("arm", Some("v7")),
            "x86" => ("386", None),
            "powerpc64" if cfg!(target_endian = "little") => ("ppc64le", None),
            "loongarch64" => ("loong64", None),
            other => (other, None),
        };
        Self::new("linux", arch, variant)
    }

    /// `linux/arm64`, `linux/arm/v7`.
    pub fn key(&self) -> String {
        let n = self.normalized();
        match n.variant {
            Some(v) => format!("{}/{}/{v}", n.os, n.architecture),
            None => format!("{}/{}", n.os, n.architecture),
        }
    }

    /// containerd's normalization: architecture aliases, and the variants
    /// that mean "the baseline" dropped (`amd64/v1`, `arm64/v8`); bare `arm`
    /// is `arm/v7`.
    fn normalized(&self) -> Platform {
        let os = self.os.to_lowercase();
        let (arch, default_variant) = match self.architecture.to_lowercase().as_str() {
            "x86_64" | "x86-64" | "amd64" => ("amd64".to_owned(), None),
            "aarch64" | "arm64" => ("arm64".to_owned(), None),
            "armhf" => ("arm".to_owned(), Some("v7")),
            "armel" => ("arm".to_owned(), Some("v6")),
            "arm" => ("arm".to_owned(), Some("v7")),
            "i386" | "386" => ("386".to_owned(), None),
            a => (a.to_owned(), None),
        };
        let variant = match (arch.as_str(), self.variant.as_deref()) {
            ("amd64", Some("v1")) | ("arm64", Some("v8")) | (_, Some("")) => None,
            (_, Some(v)) => Some(v.to_owned()),
            (_, None) => default_variant.map(str::to_owned),
        };
        Platform {
            os,
            architecture: arch,
            variant,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Descriptor {
    pub media_type: String,
    pub digest: Digest,
    pub size: u64,
    pub platform: Option<Platform>,
}

/// An image manifest: what the store needs from it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Manifest {
    pub config: Descriptor,
    pub layers: Vec<Descriptor>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Parsed {
    /// A multi-arch index (OCI index or Docker manifest list).
    Index(Vec<Descriptor>),
    Manifest(Manifest),
}

/// The parts of an image config a container runtime uses.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ImageConfig {
    pub os: String,
    pub architecture: String,
    pub user: Option<String>,
    pub env: Vec<String>,
    pub entrypoint: Vec<String>,
    pub cmd: Vec<String>,
    pub working_dir: Option<String>,
    /// Digests of the uncompressed layers, bottom first.
    pub diff_ids: Vec<Digest>,
}

/// Parses a manifest or index. `content_type` is the registry's
/// `Content-Type`; the document's own `mediaType` wins when present.
pub fn parse(bytes: &[u8], content_type: Option<&str>) -> Result<Parsed, String> {
    let v: Value =
        serde_json::from_slice(bytes).map_err(|e| format!("manifest is not JSON: {e}"))?;
    if v.get("schemaVersion").and_then(Value::as_u64) == Some(1) {
        return Err(
            "Docker schema 1 manifests are not supported (deprecated; push the image again)"
                .to_owned(),
        );
    }
    let content_type = content_type.map(|c| c.split(';').next().unwrap_or(c).trim());
    let media_type = v.get("mediaType").and_then(Value::as_str).or(content_type);
    let is_index = match media_type {
        Some(OCI_INDEX | DOCKER_LIST) => true,
        Some(OCI_MANIFEST | DOCKER_MANIFEST) => false,
        Some(other) if v.get("manifests").is_none() && v.get("layers").is_none() => {
            return Err(format!("unsupported manifest type {other:?}"));
        }
        _ => v.get("manifests").is_some(),
    };
    if is_index {
        let entries = v
            .get("manifests")
            .and_then(Value::as_array)
            .ok_or("index has no manifests")?;
        return entries
            .iter()
            .map(descriptor)
            .collect::<Result<_, _>>()
            .map(Parsed::Index);
    }
    let config = descriptor(v.get("config").ok_or("manifest has no config")?)?;
    if !CONFIG_TYPES.contains(&config.media_type.as_str()) {
        return Err(format!(
            "not a container image: config type {:?}",
            config.media_type
        ));
    }
    let layers = v
        .get("layers")
        .and_then(Value::as_array)
        .ok_or("manifest has no layers")?
        .iter()
        .map(descriptor)
        .collect::<Result<Vec<_>, _>>()?;
    for l in &layers {
        let t = l.media_type.as_str();
        if FOREIGN_LAYER_TYPES.contains(&t) {
            return Err(format!("foreign layer {} is not supported", l.digest));
        }
        if !LAYER_TYPES.contains(&t) {
            return Err(format!("unsupported layer type {t:?}"));
        }
    }
    Ok(Parsed::Manifest(Manifest { config, layers }))
}

fn descriptor(v: &Value) -> Result<Descriptor, String> {
    let s = |o: &Value, k: &str| o.get(k).and_then(Value::as_str).map(str::to_owned);
    let digest = s(v, "digest").ok_or("descriptor has no digest")?;
    Ok(Descriptor {
        media_type: s(v, "mediaType").ok_or("descriptor has no mediaType")?,
        digest: Digest::parse(&digest)?,
        size: v
            .get("size")
            .and_then(Value::as_u64)
            .ok_or("descriptor has no size")?,
        platform: v.get("platform").map(|p| Platform {
            os: s(p, "os").unwrap_or_default(),
            architecture: s(p, "architecture").unwrap_or_default(),
            variant: s(p, "variant"),
        }),
    })
}

/// Picks the index entry for `want`, as containerd's platform matcher does:
/// same OS and architecture; the exact variant first, then for `arm` the
/// closest older variant (a v7 host runs v6 and v5 images). Ties go to the
/// first entry. Entries without a platform (attestations) never match.
pub fn select<'a>(entries: &'a [Descriptor], want: &Platform) -> Result<&'a Descriptor, String> {
    let want = want.normalized();
    let rank = |d: &Descriptor| -> Option<u32> {
        if !matches!(d.media_type.as_str(), OCI_MANIFEST | DOCKER_MANIFEST) {
            return None;
        }
        let p = d.platform.as_ref()?.normalized();
        if p.os != want.os || p.architecture != want.architecture {
            return None;
        }
        if p.variant == want.variant {
            return Some(0);
        }
        let num = |v: &Option<String>| v.as_deref()?.strip_prefix('v')?.parse::<u32>().ok();
        match (
            want.architecture.as_str(),
            num(&want.variant),
            num(&p.variant),
        ) {
            ("arm", Some(w), Some(h)) if h < w => Some(w - h),
            _ => None,
        }
    };
    entries
        .iter()
        .filter_map(|d| Some((rank(d)?, d)))
        .min_by_key(|(r, _)| *r)
        .map(|(_, d)| d)
        .ok_or_else(|| {
            let have: Vec<String> = entries
                .iter()
                .filter_map(|d| d.platform.as_ref().map(Platform::key))
                .collect();
            format!(
                "no manifest for platform {} (image has: {})",
                want.key(),
                have.join(", ")
            )
        })
}

pub fn parse_config(bytes: &[u8]) -> Result<ImageConfig, String> {
    let v: Value =
        serde_json::from_slice(bytes).map_err(|e| format!("image config is not JSON: {e}"))?;
    let s = |o: Option<&Value>, k: &str| {
        o.and_then(|o| o.get(k))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let list = |o: Option<&Value>, k: &str| -> Vec<String> {
        o.and_then(|o| o.get(k))
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let rootfs = v.get("rootfs").ok_or("image config has no rootfs")?;
    if rootfs.get("type").and_then(Value::as_str) != Some("layers") {
        return Err("image config rootfs type is not \"layers\"".to_owned());
    }
    let diff_ids = rootfs
        .get("diff_ids")
        .and_then(Value::as_array)
        .ok_or("image config has no rootfs.diff_ids")?
        .iter()
        .map(|d| Digest::parse(d.as_str().unwrap_or_default()))
        .collect::<Result<_, _>>()?;
    let c = v.get("config");
    Ok(ImageConfig {
        os: s(Some(&v), "os").unwrap_or_default(),
        architecture: s(Some(&v), "architecture").unwrap_or_default(),
        user: s(c, "User"),
        env: list(c, "Env"),
        entrypoint: list(c, "Entrypoint"),
        cmd: list(c, "Cmd"),
        working_dir: s(c, "WorkingDir"),
        diff_ids,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(n: u8) -> String {
        format!("sha256:{}", format!("{n:02x}").repeat(32))
    }

    fn entry(n: u8, platform: &str) -> String {
        let mut parts = platform.split('/');
        let (os, arch, var) = (parts.next().unwrap(), parts.next().unwrap(), parts.next());
        let var = var.map_or(String::new(), |v| format!(r#","variant":"{v}""#));
        format!(
            r#"{{"mediaType":"{OCI_MANIFEST}","digest":"{}","size":1,"platform":{{"os":"{os}","architecture":"{arch}"{var}}}}}"#,
            d(n)
        )
    }

    fn index(entries: &[String]) -> Vec<Descriptor> {
        let json = format!(
            r#"{{"schemaVersion":2,"manifests":[{}]}}"#,
            entries.join(",")
        );
        match parse(json.as_bytes(), Some(OCI_INDEX)).unwrap() {
            Parsed::Index(e) => e,
            p => panic!("{p:?}"),
        }
    }

    #[test]
    fn selects_the_host_platform() {
        let idx = index(&[
            entry(1, "unknown/unknown"),
            entry(2, "linux/arm/v6"),
            entry(3, "linux/arm64/v8"),
            entry(4, "linux/amd64/v3"),
            entry(5, "linux/amd64"),
            entry(6, "linux/arm/v7"),
            entry(7, "windows/amd64"),
        ]);
        let pick = |os, arch, var| {
            select(&idx, &Platform::new(os, arch, var)).map(|d| d.digest.to_string())
        };
        assert_eq!(
            pick("linux", "amd64", None),
            Ok(d(5)),
            "v3 is not the baseline"
        );
        assert_eq!(pick("linux", "x86_64", Some("v1")), Ok(d(5)));
        assert_eq!(pick("linux", "amd64", Some("v3")), Ok(d(4)));
        assert_eq!(pick("linux", "arm64", None), Ok(d(3)), "arm64/v8 is arm64");
        assert_eq!(pick("linux", "arm", None), Ok(d(6)), "bare arm is v7");
        assert_eq!(pick("linux", "arm", Some("v6")), Ok(d(2)));
        assert_eq!(pick("windows", "amd64", None), Ok(d(7)));
        let err = pick("linux", "riscv64", None).unwrap_err();
        assert!(
            err.contains("linux/riscv64") && err.contains("linux/arm/v6"),
            "{err}"
        );
    }

    #[test]
    fn arm_falls_back_to_the_closest_older_variant() {
        let idx = index(&[entry(1, "linux/arm/v5"), entry(2, "linux/arm/v6")]);
        let got = select(&idx, &Platform::new("linux", "arm", Some("v7"))).unwrap();
        assert_eq!(got.digest.to_string(), d(2));
        let idx = index(&[entry(1, "linux/arm/v8")]);
        assert!(select(&idx, &Platform::new("linux", "arm", Some("v7"))).is_err());
    }

    #[test]
    fn parses_docker_and_oci_manifests() {
        let m = format!(
            r#"{{"schemaVersion":2,"mediaType":"{DOCKER_MANIFEST}",
              "config":{{"mediaType":"application/vnd.docker.container.image.v1+json","digest":"{}","size":10}},
              "layers":[{{"mediaType":"application/vnd.docker.image.rootfs.diff.tar.gzip","digest":"{}","size":20}}]}}"#,
            d(1),
            d(2)
        );
        let Parsed::Manifest(m) = parse(m.as_bytes(), None).unwrap() else {
            panic!()
        };
        assert_eq!((m.config.size, m.layers.len()), (10, 1));
        // An OCI manifest without mediaType, typed by Content-Type.
        let m = format!(
            r#"{{"schemaVersion":2,
              "config":{{"mediaType":"application/vnd.oci.image.config.v1+json","digest":"{}","size":10}},
              "layers":[]}}"#,
            d(1)
        );
        let ct = format!("{OCI_MANIFEST}; charset=utf-8");
        assert!(matches!(
            parse(m.as_bytes(), Some(&ct)),
            Ok(Parsed::Manifest(_))
        ));
    }

    #[test]
    fn rejects_what_is_not_a_runnable_image() {
        let with = |config: &str, layer: &str| {
            format!(
                r#"{{"schemaVersion":2,"mediaType":"{OCI_MANIFEST}",
                  "config":{{"mediaType":"{config}","digest":"{}","size":1}},
                  "layers":[{{"mediaType":"{layer}","digest":"{}","size":1}}]}}"#,
                d(1),
                d(2)
            )
        };
        let oci_cfg = "application/vnd.oci.image.config.v1+json";
        for (doc, want) in [
            (
                with("application/vnd.cncf.helm.config.v1+json", LAYER_TYPES[0]),
                "not a container image",
            ),
            (with(oci_cfg, FOREIGN_LAYER_TYPES[3]), "foreign layer"),
            (
                with(oci_cfg, "application/x-other"),
                "unsupported layer type",
            ),
            (
                r#"{"schemaVersion":1,"fsLayers":[]}"#.to_owned(),
                "schema 1",
            ),
        ] {
            let err = parse(doc.as_bytes(), None).unwrap_err();
            assert!(err.contains(want), "{err}");
        }
    }

    #[test]
    fn parses_image_config() {
        let c = format!(
            r#"{{"architecture":"amd64","os":"linux",
              "config":{{"User":"1000:1000","Env":["PATH=/bin"],"Entrypoint":["/init"],"Cmd":null,"WorkingDir":""}},
              "rootfs":{{"type":"layers","diff_ids":["{}","{}"]}}}}"#,
            d(1),
            d(2)
        );
        let c = parse_config(c.as_bytes()).unwrap();
        assert_eq!(c.user.as_deref(), Some("1000:1000"));
        assert_eq!(c.entrypoint, ["/init"]);
        assert!(c.cmd.is_empty() && c.working_dir.is_none());
        assert_eq!(c.diff_ids.len(), 2);
    }
}
