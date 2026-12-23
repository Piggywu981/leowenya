//! Release selection is repeated at install time. The UI supplies a tag, never URLs.
use super::*;
use serde::de::DeserializeOwned;

// v0.1.0 is the first fork release with the shared launcher/core build stamp.
const FIRST_PAIRED_BUILD: &str = "0.1.0";

pub(super) fn stable(tag: &str) -> Option<SemVer> {
    let version = parse_semver(tag)?;
    (tag == format!("v{}.{}.{}", version.major, version.minor, version.patch)).then_some(version)
}

fn rollback_version(tag: &str) -> Result<SemVer> {
    rollback_version_for(tag, CURRENT_VERSION)
}

fn rollback_version_for(tag: &str, current: &str) -> Result<SemVer> {
    let version = stable(tag).context("Choose a stable release tag such as v0.1.1")?;
    ensure!(
        version >= parse_semver(FIRST_PAIRED_BUILD).unwrap()
            && version < parse_semver(current).context("Invalid launcher version")?,
        "Choose an older Leowenya release from v{FIRST_PAIRED_BUILD} onward"
    );
    Ok(version)
}

pub(super) fn response_text(response: reqwest::blocking::Response, limit: u64) -> Result<String> {
    ensure!(allowed_response_url(response.url()), "Unexpected release host");
    let mut text = String::new();
    response.take(limit + 1).read_to_string(&mut text)?;
    ensure!(
        text.len() as u64 <= limit,
        "Release response exceeds size limit"
    );
    Ok(text)
}

fn fetch<T: DeserializeOwned>(source: Source, suffix: &str) -> Result<T> {
    let client = http_client(Duration::from_secs(20))?;
    let mut request = client.get(format!("{}{suffix}", source.api()));
    if source == Source::GitHub {
        request = request
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
    } else {
        request = request.header("Accept", "application/json");
    }
    let name = source.name();
    let response = request
        .send()
        .with_context(|| format!("Checking {name} for releases"))?;
    ensure!(
        response.status().is_success(),
        "{name} returned HTTP {}",
        response.status()
    );
    serde_json::from_str(&response_text(response, 8 * 1024 * 1024)?)
        .with_context(|| format!("Parsing {name} release metadata"))
}

fn info(source: Source, release: GitHubRelease, requested: Option<&str>) -> Result<UpdateInfo> {
    let tag = release.tag_name.as_str();
    ensure!(
        !release.draft && !release.prerelease && stable(tag).is_some(),
        "Expected a stable release"
    );
    if let Some(expected) = requested {
        ensure!(
            tag == expected,
            "Requested {expected}, but {} returned {tag}",
            source.name()
        );
    }
    let page = source.page();
    let release_url = format!("{page}/tag/{tag}");
    ensure!(release.html_url == release_url, "Unexpected release page");
    let asset = |name: &str| -> Result<&GitHubAsset> {
        let mut matches = release
            .assets
            .iter()
            .filter(|a| a.name.eq_ignore_ascii_case(name));
        let file = matches
            .next()
            .with_context(|| format!("{tag} is missing {name}"))?;
        ensure!(
            matches.next().is_none() && file.name == name,
            "Ambiguous release asset {name}"
        );
        ensure!(
            file.browser_download_url == format!("{page}/download/{tag}/{name}"),
            "Unexpected {name} URL for {tag}"
        );
        Ok(file)
    };
    let zip = asset(ASSET_NAME)?;
    let sums = asset(CHECKSUMS_NAME)?;
    ensure!(
        (1..=MAX_RELEASE_ZIP).contains(&zip.size) && (1..=65536).contains(&sums.size),
        "Invalid release asset size"
    );
    let latest_version = tag[1..].to_owned();
    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_owned(),
        update_available: is_newer(CURRENT_VERSION, &latest_version),
        latest_version,
        release_name: release
            .name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| tag.to_owned()),
        release_url,
        notes: release.body.unwrap_or_default(),
        asset_url: Some(zip.browser_download_url.clone()),
        asset_size: Some(zip.size),
        checksums_url: Some(sums.browser_download_url.clone()),
        source: source.name().to_owned(),
    })
}

pub(super) fn release(source: Source, tag: Option<&str>) -> Result<UpdateInfo> {
    let suffix = match tag {
        Some(tag) => {
            ensure!(stable(tag).is_some(), "Invalid release tag");
            format!("/tags/{tag}")
        }
        None => "/latest".to_owned(),
    };
    info(source, fetch(source, &suffix)?, tag)
}

pub(super) fn rollback(tag: &str) -> Result<UpdateInfo> {
    rollback_version(tag)?;
    first_available(|source| release(source, Some(tag))).with_context(|| format!("Could not verify {tag}"))
}

fn eligible(source: Source, releases: Vec<GitHubRelease>) -> Vec<UpdateInfo> {
    eligible_for(source, releases, CURRENT_VERSION)
}

fn eligible_for(source: Source, releases: Vec<GitHubRelease>, current: &str) -> Vec<UpdateInfo> {
    let mut versions = std::collections::BTreeMap::new();
    for release in releases {
        if let Ok(version) = rollback_version_for(&release.tag_name, current)
            && let Ok(info) = info(source, release, None)
        {
            versions.entry(version).or_insert(info);
        }
    }
    versions.into_values().rev().collect()
}

fn list(source: Source) -> Result<Vec<UpdateInfo>> {
    let suffix = match source {
        Source::GitHub => "?per_page=100",
        Source::Vodka | Source::Mirror => "?limit=100",
    };
    Ok(eligible(source, fetch(source, suffix)?))
}

pub fn previous_releases() -> Result<Vec<UpdateInfo>> {
    previous_releases_with(list)
}

fn previous_releases_with(mut fetch_list: impl FnMut(Source) -> Result<Vec<UpdateInfo>>) -> Result<Vec<UpdateInfo>> {
    let mut answered = false;
    let result = first_available(|source| {
        let releases = fetch_list(source)?;
        answered = true;
        ensure!(!releases.is_empty(), "No eligible previous releases");
        Ok(releases)
    });
    match result {
        Err(_) if answered => Ok(Vec::new()),
        other => other,
    }
}

// The checksum authenticates the ZIP against the release metadata. Check the
// actual payload as well to catch mislabelled or mixed release artifacts.
pub(super) fn build_stamp(exe: &[u8]) -> Result<&[u8]> {
    ensure!(exe.starts_with(b"MZ"), "Not a Leowenya executable");
    let mut stamp = None;
    for (offset, _) in exe.iter().enumerate().filter(|(_, b)| **b == b'L') {
        let Some(id) = exe[offset..]
            .strip_prefix(b"Leowenya-BUILD-ID:")
            .and_then(|tail| tail.get(..28))
        else {
            continue;
        };
        if id[..12].iter().all(u8::is_ascii_hexdigit)
            && id[12] == b'-'
            && id[13..27].iter().all(u8::is_ascii_digit)
            && id[27] == b';'
        {
            ensure!(
                stamp.is_none_or(|prev| prev == id),
                "Conflicting Leowenya build IDs"
            );
            stamp = Some(id);
        }
    }
    stamp.context("Missing Leowenya build ID")
}

// A suffix alone does not prove this is a self-update artifact. The runner
// also carries a build ID, so require the launcher's config filename as well.
pub(super) fn launcher_backup(bytes: &[u8]) -> bool {
    const CONFIG: &[u8] = b"launcher-config.json";
    build_stamp(bytes).is_ok() && bytes.windows(CONFIG.len()).any(|word| word == CONFIG)
}

pub(super) fn verify_pair(tag: &str, core: &[u8], launcher: &[u8]) -> Result<()> {
    let version = rollback_version(tag)?;
    ensure!(
        build_stamp(core)? == build_stamp(launcher)?,
        "Launcher and runner builds do not match"
    );
    // Tauri writes both file and product versions in VS_FIXEDFILEINFO.
    // Include its resource key and padding to avoid matching a stray DWORD.
    let ms =
        u32::from(u16::try_from(version.major)?) << 16 | u32::from(u16::try_from(version.minor)?);
    let ls = u32::from(u16::try_from(version.patch)?) << 16;
    let fixed: Vec<u8> = [0xfeef04bd, 0x10000, ms, ls, ms, ls]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let key = b"V\0S\0_\0V\0E\0R\0S\0I\0O\0N\0_\0I\0N\0F\0O\0\0\0\0\0";
    ensure!(
        launcher.iter().enumerate().any(|(i, byte)| *byte == 0xbd
            && launcher[..i].ends_with(key)
            && launcher[i..].starts_with(&fixed)),
        "Downloaded launcher does not report version {tag}"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(source: Source, tag: &str) -> GitHubRelease {
        GitHubRelease {
            tag_name: tag.into(),
            name: None,
            body: None,
            html_url: format!("{}/tag/{tag}", source.page()),
            draft: false,
            prerelease: false,
            assets: [ASSET_NAME, CHECKSUMS_NAME]
                .map(|name| GitHubAsset {
                    name: name.into(),
                    size: 42,
                    browser_download_url: format!("{}/download/{tag}/{name}", source.page()),
                })
                .into(),
        }
    }



    #[test]
    fn first_party_release_requires_exact_first_party_assets() {
        let source = Source::Vodka;
        let tag = "v0.9.0";
        let release = info(source, fixture(source, tag), Some(tag)).unwrap();
        assert_eq!(release.source, "git.leowenya.build");
        assert!(allowed_update_url(release.checksums_url.as_deref().unwrap()));
        let mut bad = fixture(source, tag);
        bad.assets[1].browser_download_url = cdn_zip(tag).unwrap();
        assert!(info(source, bad, Some(tag)).is_err());
    }

    #[test]
    fn mirror_must_match_requested_tag_and_all_urls() {
        let mirror = Source::Mirror;
        let tag = "v0.5.0";
        assert!(info(mirror, fixture(mirror, tag), Some(tag)).is_ok());
        assert!(info(mirror, fixture(mirror, tag), Some("v0.5.1")).is_err());
        let mut bad = fixture(mirror, tag);
        bad.assets[1].browser_download_url = fixture(Source::GitHub, tag)
            .assets
            .remove(1)
            .browser_download_url;
        assert!(info(mirror, bad, Some(tag)).is_err());
        let mut dup = fixture(mirror, tag);
        dup.assets.push(fixture(mirror, tag).assets.remove(0));
        assert!(info(mirror, dup, Some(tag)).is_err());
    }

    #[test]
    fn build_stamp_requires_the_paired_stamp_shape() {
        let core = b"MZ...Leowenya-BUILD-ID:123456789abc-20261212000000;";
        assert_eq!(
            build_stamp(core).unwrap(),
            b"123456789abc-20261212000000;"
        );
        assert!(build_stamp(b"MZ...Leowenya-BUILD-ID:dev;").is_err());
        assert!(build_stamp(b"not an exe").is_err());
    }

    #[test]
    fn accepts_only_canonical_paired_older_versions() {
        for tag in ["v0.1.0", "v0.1.1"] {
            assert!(rollback_version_for(tag, "0.1.2").is_ok(), "{tag}");
        }
        for tag in ["v0.0.9", "v0.1.2", "v0.2.0", "0.1.1", "v0.1", "v0.1.1-beta"] {
            assert!(rollback_version_for(tag, "0.1.2").is_err(), "{tag}");
        }
    }

    #[test]
    fn history_excludes_newer_current_draft_and_duplicate_versions() {
        let mut fixtures = ["v0.1.2", "v0.2.0", "v0.1.1", "v0.1.0", "v0.1.1"]
            .map(|tag| fixture(Source::GitHub, tag))
            .into_iter()
            .collect::<Vec<_>>();
        let mut draft = fixture(Source::GitHub, "v0.1.1");
        draft.draft = true;
        fixtures.push(draft);
        let history = eligible_for(Source::GitHub, fixtures, "0.1.2");
        let versions: Vec<&str> = history.iter().map(|i| i.latest_version.as_str()).collect();
        assert_eq!(versions, ["0.1.1", "0.1.0"]);
    }

    #[test]
    fn missing_or_null_title_and_notes_use_the_release_tag() {
        for nullable in [false, true] {
            let mut json = serde_json::json!({
                "tag_name":"v0.5.0", "draft":false, "prerelease":false,
                "html_url":"https://github.com/Piggywu981/leowenya/releases/tag/v0.5.0"
            });
            if nullable {
                json["name"] = serde_json::Value::Null;
                json["body"] = serde_json::Value::Null;
            }
            let mut release: GitHubRelease = serde_json::from_value(json).unwrap();
            release.assets = fixture(Source::GitHub, "v0.5.0").assets;
            let result = info(Source::GitHub, release, None).unwrap();
            assert_eq!(result.release_name, "v0.5.0");
            assert_eq!(result.notes, "");
        }
    }

    #[test]
    fn empty_history_falls_through_and_is_distinct_from_network_failure() {
        let entries = previous_releases_with(|source| match source {
            Source::Vodka => Ok(Vec::new()),
            Source::GitHub => bail!("HTTP 451"),
            Source::Mirror => Ok(vec![info(source, fixture(source, "v0.5.0"), None)?]),
        }).unwrap();
        assert_eq!(entries[0].source, Source::Mirror.name());
        assert!(previous_releases_with(|_| Ok(Vec::new())).unwrap().is_empty());
        assert!(previous_releases_with(|_| bail!("offline")).is_err());
    }

    #[test]
    #[ignore = "Live read-only request to all release hosts"]
    fn official_history_and_mirror_tags_are_usable() {
        for source in [Source::Vodka, Source::GitHub, Source::Mirror] {
            let history = list(source).unwrap();
            let first = history.first().expect("no eligible versions");
            let tag = format!("v{}", first.latest_version);
            let exact = release(source, Some(&tag)).unwrap();
            assert_eq!(first.asset_url, exact.asset_url);
            assert_eq!(first.checksums_url, exact.checksums_url);
            assert_eq!(first.asset_size, exact.asset_size);
            println!("{source:?}: {} releases through {tag}", history.len());
        }
    }
}
