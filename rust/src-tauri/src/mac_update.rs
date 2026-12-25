use semver::Version;
use std::process::Command;

const RELEASES: &str = "https://github.com/khalil-wei/ClipShelf/releases";
const CHECK_FAILED: &str = "无法检查更新，请确认网络可访问 GitHub 后重试。";

pub struct Update {
    pub version: String,
    pub url: String,
}

fn head(url: &str) -> Result<Option<String>, String> {
    // 只查正式版和附件的跳转，不下载 DMG。-q 禁用用户的 curl 配置，避免改变请求行为。
    let output = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--silent",
            "--head",
            "--max-time",
            "15",
            "--output",
            "/dev/null",
            "--write-out",
            "%{http_code} %{redirect_url}",
            url,
        ])
        .output()
        .map_err(|_| CHECK_FAILED)?;
    if !output.status.success() {
        return Err(CHECK_FAILED.into());
    }
    let response = String::from_utf8(output.stdout).map_err(|_| CHECK_FAILED)?;
    if response.starts_with("404 ") {
        return Ok(None);
    }
    response
        .strip_prefix("302 ")
        .map(|url| Some(url.to_owned()))
        .ok_or_else(|| CHECK_FAILED.into())
}

pub fn check(current: &Version) -> Result<Option<Update>, String> {
    let latest = head(&format!("{RELEASES}/latest"))?.ok_or(CHECK_FAILED)?;
    let version = latest
        .strip_prefix(&format!("{RELEASES}/tag/v"))
        .and_then(|tag| Version::parse(tag).ok())
        .filter(|v| v.pre.is_empty() && v.build.is_empty())
        .ok_or("无法识别最新正式版，请稍后重试。")?;
    if version.cmp_precedence(current).is_le() {
        return Ok(None);
    }

    // Windows 和 macOS 分开上传。只向浏览器传递固定仓库的永久地址，避免临时跳转过期。
    let url = format!("{RELEASES}/download/v{version}/ClipShelf_{version}_aarch64.dmg");
    let asset = head(&url)?
        .ok_or_else(|| format!("{version} 的 Apple Silicon 安装包尚未发布，请稍后重试。"))?;
    if !asset.starts_with("https://release-assets.githubusercontent.com/") {
        return Err(CHECK_FAILED.into());
    }
    Ok(Some(Update {
        version: version.to_string(),
        url,
    }))
}
