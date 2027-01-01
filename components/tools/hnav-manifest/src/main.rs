/*
 * hnav-manifest — H-Navigator Build Metadata Generator
 *
 * Copyright (C) 2026 Chris McGimpsey-Jones <chrisjones.unixmen@gmail.com>
 *
 * This Source Code Form is subject to the terms of the
 * Mozilla Public License, v. 2.0.
 *
 * If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/.
 */


use serde::Serialize;
use std::{
    collections::BTreeSet,
    env,
    error::Error,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process,
    time::{SystemTime, UNIX_EPOCH},
};

const DEFAULT_EXECUTABLE_PATH: &str = "/opt/hlinux/brave-nightly/brave-browser-nightly";

#[derive(Debug)]
struct Config {
    browser_dir: PathBuf,
    output: PathBuf,
    executable_path: PathBuf,
    profile_path: PathBuf,
    expected_brave_version: String,
    expected_chromium_version: String,
    brave_core_revision: String,
    chromium_revision: String,
    html_template: PathBuf,
    html_output: PathBuf,
}

#[derive(Serialize)]
struct Manifest {
    browser: Browser,
    platform: Platform,
    javascript: Javascript,
    user_agent: String,
    runtime: Runtime,
    variations: Variations,
}

#[derive(Serialize)]
struct Browser {
    name: &'static str,
    version: String,
    engine: &'static str,
    engine_version: String,
    build_type: &'static str,
    channel: &'static str,
    architecture: &'static str,
    brave_core_revision: String,
    chromium_revision: String,
}

#[derive(Serialize)]
struct Platform {
    os: &'static str,
}

#[derive(Serialize)]
struct Javascript {
    engine: &'static str,
    version: String,
}

#[derive(Serialize)]
struct Runtime {
    command_line: Option<Vec<String>>,
    executable_path: String,
    profile_path: String,
}

#[derive(Serialize)]
struct Variations {
    source: &'static str,
    command_line_variations: Option<String>,
    active_variations: Option<Vec<String>>,
}

fn usage() {
    eprintln!(
        "Usage: hnav-manifest \\\n\
         --browser-dir PATH \\\n\
         --output PATH \\\n\
         --html-template PATH \\\n\
         --html-output PATH \\\n\
         --profile-path PATH \\\n\
         --expected-brave-version VERSION \\\n\
         --expected-chromium-version VERSION \\\n\
         --brave-core-revision SHA1 \\\n\
         --chromium-revision SHA1 \\\n\
         [--executable-path PATH]"
    );
}

fn parse_args() -> Result<Config, Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let mut values = std::collections::BTreeMap::<String, OsString>::new();

    while let Some(argument) = args.next() {
        let key = argument
            .into_string()
            .map_err(|_| "argument name is not valid UTF-8")?;

        if key == "--help" || key == "-h" {
            usage();
            process::exit(0);
        }

        if !key.starts_with("--") {
            return Err(format!("unexpected argument: {key}").into());
        }

        if !matches!(
            key.as_str(),
            "--browser-dir"
                | "--output"
                | "--profile-path"
                | "--expected-brave-version"
                | "--expected-chromium-version"
                | "--brave-core-revision"
                | "--chromium-revision"
                | "--executable-path"
                | "--html-template"
                | "--html-output"
        ) {
            return Err(format!("unknown option: {key}").into());
        }

        let value = args
            .next()
            .ok_or_else(|| format!("missing value for {key}"))?;

        if values.insert(key.clone(), value).is_some() {
            return Err(format!("duplicate option: {key}").into());
        }
    }

    fn required(
        values: &std::collections::BTreeMap<String, OsString>,
        key: &str,
    ) -> Result<String, Box<dyn Error>> {
        values
            .get(key)
            .ok_or_else(|| format!("required option missing: {key}").into())
            .and_then(|value| {
                value
                    .to_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .ok_or_else(|| format!("invalid value for {key}").into())
            })
    }

    let executable_path = values
        .get("--executable-path")
        .and_then(|v| v.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_EXECUTABLE_PATH);

    Ok(Config {
        browser_dir: PathBuf::from(required(&values, "--browser-dir")?),
        output: PathBuf::from(required(&values, "--output")?),
        html_template: PathBuf::from(required(&values, "--html-template")?),
        html_output: PathBuf::from(required(&values, "--html-output")?),
        profile_path: PathBuf::from(required(&values, "--profile-path")?),
        expected_brave_version: required(&values, "--expected-brave-version")?,
        expected_chromium_version: required(&values, "--expected-chromium-version")?,
        brave_core_revision: required(&values, "--brave-core-revision")?,
        chromium_revision: required(&values, "--chromium-revision")?,
        executable_path: PathBuf::from(executable_path),
    })
}

fn validate_version(value: &str, components: usize) -> bool {
    let parts: Vec<&str> = value.split('.').collect();

    parts.len() == components
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

fn validate_revision(value: &str, name: &str) -> Result<(), Box<dyn Error>> {
    if value.len() != 40 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!("{name} is not a valid 40-character hexadecimal revision").into());
    }

    Ok(())
}

fn read_required(path: &Path) -> Result<Vec<u8>, Box<dyn Error>> {
    if !path.is_file() {
        return Err(format!("required file is missing: {}", path.display()).into());
    }

    Ok(fs::read(path)?)
}

fn extract_version_pair(data: &[u8]) -> Result<(String, String), Box<dyn Error>> {
    const MARKER: &[u8] = b" Chromium: ";

    let mut matches = BTreeSet::new();

    for (position, window) in data.windows(MARKER.len()).enumerate() {
        if window != MARKER {
            continue;
        }

        let mut left_start = position;

        while left_start > 0
            && (data[left_start - 1].is_ascii_digit() || data[left_start - 1] == b'.')
        {
            left_start -= 1;
        }

        let brave = std::str::from_utf8(&data[left_start..position])?;

        let right_start = position + MARKER.len();
        let mut right_end = right_start;

        while right_end < data.len()
            && (data[right_end].is_ascii_digit() || data[right_end] == b'.')
        {
            right_end += 1;
        }

        let chromium = std::str::from_utf8(&data[right_start..right_end])?;

        if validate_version(brave, 3) && validate_version(chromium, 4) {
            matches.insert((brave.to_owned(), chromium.to_owned()));
        }
    }

    if matches.len() != 1 {
        return Err(format!(
            "expected exactly one unique Brave/Chromium version pair; found {}",
            matches.len()
        )
        .into());
    }

    matches
        .into_iter()
        .next()
        .ok_or_else(|| "version metadata not found".into())
}

fn extract_v8_version(data: &[u8]) -> Result<String, Box<dyn Error>> {
    const MARKERS: [&[u8]; 2] = [
        b";T",
        b"'B",
    ];

    let mut matches = BTreeSet::new();

    for marker in MARKERS {
        for (position, window) in data.windows(marker.len()).enumerate() {
            if window != marker {
                continue;
            }

            let start = position + marker.len();
            let mut end = start;

            while end < data.len()
                && (data[end].is_ascii_digit() || data[end] == b'.')
            {
                end += 1;
            }

            let version = std::str::from_utf8(&data[start..end])?;

            if validate_version(version, 4) {
                matches.insert(version.to_owned());
            }
        }
    }

    if matches.len() != 1 {
        return Err(format!(
            "expected exactly one unique V8 version; found {}",
            matches.len()
        )
        .into());
    }

    matches
        .into_iter()
        .next()
        .ok_or_else(|| "V8 version metadata not found".into())
}

fn atomic_write(path: &Path, contents: &[u8]) -> Result<(), Box<dyn Error>> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    if !parent.is_dir() {
        return Err(format!("output directory does not exist: {}", parent.display()).into());
    }

    let file_name = path
        .file_name()
        .ok_or("output path has no filename")?
        .to_string_lossy();

    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();

    let temporary = parent.join(format!(".{file_name}.{}.{}.tmp", process::id(), nonce));

    let result = (|| -> Result<(), Box<dyn Error>> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o644)
            .open(&temporary)?;

        file.write_all(contents)?;
        file.sync_all()?;
        drop(file);

        fs::rename(&temporary, path)?;

        File::open(parent)?.sync_all()?;

        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }

    result
}

fn generate_html(
    template_path: &Path,
    output_path: &Path,
    json: &[u8],
) -> Result<(), Box<dyn Error>> {
    const MARKER: &str = "__HNAV_MANIFEST_JSON__";

    let template = fs::read_to_string(template_path)?;

    if template.matches(MARKER).count() != 1 {
        return Err(format!(
            "HTML template must contain exactly one {MARKER} marker"
        )
        .into());
    }

    let json = std::str::from_utf8(json)?;

    // Prevent embedded JSON from terminating its script element
    let safe_json = json
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e");

    let html = template.replace(MARKER, &safe_json);

    atomic_write(output_path, html.as_bytes())?;

    println!("HTML page written: {}", output_path.display());

    Ok(())
}

fn run() -> Result<(), Box<dyn Error>> {
    let config = parse_args()?;

    validate_revision(&config.brave_core_revision, "Brave Core revision")?;
    validate_revision(&config.chromium_revision, "Chromium revision")?;

    if !validate_version(&config.expected_brave_version, 3) {
        return Err("invalid expected Brave version".into());
    }

    if !validate_version(&config.expected_chromium_version, 4) {
        return Err("invalid expected Chromium version".into());
    }

    if !config.executable_path.is_absolute() || !config.profile_path.is_absolute() {
        return Err("executable and profile paths must be absolute".into());
    }

    let brave_binary = config.browser_dir.join("brave");
    let v8_snapshot = config.browser_dir.join("v8_context_snapshot.bin");

    let brave_data = read_required(&brave_binary)?;
    let snapshot_data = read_required(&v8_snapshot)?;

    let (brave_version, chromium_version) = extract_version_pair(&brave_data)?;

    if brave_version != config.expected_brave_version {
        return Err(format!(
            "installed Brave version mismatch: expected {}, found {}",
            config.expected_brave_version, brave_version
        )
        .into());
    }

    if chromium_version != config.expected_chromium_version {
        return Err(format!(
            "installed Chromium version mismatch: expected {}, found {}",
            config.expected_chromium_version, chromium_version
        )
        .into());
    }

    let v8_version = extract_v8_version(&snapshot_data)?;

    let chromium_major = chromium_version
        .split('.')
        .next()
        .ok_or("invalid Chromium major version")?
        .to_owned();

    let manifest = Manifest {
        browser: Browser {
            name: "Brave",
            version: brave_version,
            engine: "Chromium",
            engine_version: chromium_version,
            build_type: "Official Build",
            channel: "nightly",
            architecture: env::consts::ARCH,
            brave_core_revision: config.brave_core_revision,
            chromium_revision: config.chromium_revision,
        },
        platform: Platform { os: "Linux" },
        javascript: Javascript {
            engine: "V8",
            version: v8_version,
        },
        user_agent: format!(
            "Mozilla/5.0 (X11; Linux {}) AppleWebKit/537.36 \
             (KHTML, like Gecko) Chrome/{chromium_major}.0.0.0 Safari/537.36",
            env::consts::ARCH
        ),
        runtime: Runtime {
            command_line: None,
            executable_path: config.executable_path.to_string_lossy().into_owned(),
            profile_path: config.profile_path.to_string_lossy().into_owned(),
        },
        variations: Variations {
            source: "variations server (command line or about flags)",
            command_line_variations: None,
            active_variations: None,
        },
    };

    let mut json = serde_json::to_vec_pretty(&manifest)?;
    json.push(b'\n');

    // Write the machine-readable manifest
    atomic_write(&config.output, &json)?;

    println!("Manifest written: {}", config.output.display());

    // Generate the matching H-Navigator browser information page
    generate_html(
        &config.html_template,
        &config.html_output,
        &json,
    )?;

    println!("Brave:   {}", manifest.browser.version);
    println!("Chromium: {}", manifest.browser.engine_version);
    println!("V8:      {}", manifest.javascript.version);

    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("hnav-manifest: {error}");
        process::exit(1);
    }
}
