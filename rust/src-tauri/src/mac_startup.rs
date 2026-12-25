use plist::{Dictionary, Value};
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

const LABEL: &str = "io.github.clipshelf.desktop.login";
const INSTALL_HINT: &str = "请先将 ClipShelf 拖入「应用程序」，从那里打开后再启用登录启动。";

// 直接启动包内程序并传入后台参数，避免登录时通过 Finder 再次激活面板。
static LOGIN_ITEM: LazyLock<Option<(PathBuf, Value)>> = LazyLock::new(|| {
    let exe = env::current_exe().ok()?;
    let path = env::home_dir()?
        .join("Library/LaunchAgents")
        .join(format!("{LABEL}.plist"));
    Some((path, launch_agent(&exe)?))
});

fn launch_agent(exe: &Path) -> Option<Value> {
    // 磁盘映像和系统隔离运行的临时路径在下次登录时可能已失效。
    if !exe.parent()?.ends_with("Contents/MacOS")
        || !exe
            .file_name()?
            .to_str()?
            .eq_ignore_ascii_case(env!("CARGO_PKG_NAME"))
        || exe.starts_with("/Volumes")
        || exe.iter().any(|part| part == "AppTranslocation")
    {
        return None;
    }
    let mut job = Dictionary::new();
    job.insert("Label".into(), LABEL.into());
    job.insert("RunAtLoad".into(), true.into());
    job.insert(
        "ProgramArguments".into(),
        Value::Array(vec![exe.to_str()?.into(), "--background".into()]),
    );
    Some(Value::Dictionary(job))
}

pub fn supported() -> bool {
    LOGIN_ITEM.is_some()
}

#[derive(PartialEq, Debug)]
pub enum LoginItem {
    Off,
    Current,
    Moved,
}

pub fn startup_read() -> Result<LoginItem, String> {
    let Some((path, expected)) = LOGIN_ITEM.as_ref() else {
        return Ok(LoginItem::Off);
    };
    Ok(match read_agent(path)? {
        None => LoginItem::Off,
        Some(job) if &job == expected => LoginItem::Current,
        Some(_) => LoginItem::Moved,
    })
}

pub fn startup_set(enabled: bool) -> Result<impl FnOnce() -> Result<(), String>, String> {
    let (path, job) = LOGIN_ITEM.as_ref().ok_or(INSTALL_HINT)?;
    let previous = read_agent(path)?;
    let next = enabled.then_some(job);
    let changed = previous.as_ref() != next;
    if changed {
        write_agent(path, next)?;
    }
    // 旧位置和未启用不能只用一个布尔值回滚，否则保存失败会丢掉原启动项。
    Ok(move || {
        if changed && read_agent(path)?.as_ref() == next {
            write_agent(path, previous.as_ref())?;
        }
        Ok(())
    })
}

fn read_agent(path: &Path) -> Result<Option<Value>, String> {
    if !crate::media::exists(path).map_err(|_| "无法检查登录启动项。")? {
        return Ok(None);
    }
    crate::media::regular(path).map_err(|_| "登录启动项不是普通文件。")?;
    let current = Value::from_file(path).map_err(|_| "无法读取登录启动项。")?;
    // 只有本应用生成的后台启动命令允许迁移，不能凭同名 Label 覆盖其他任务。
    let executable = current
        .as_dictionary()
        .and_then(|d| d.get("ProgramArguments"))
        .and_then(Value::as_array)
        .and_then(|args| args.first())
        .and_then(Value::as_string)
        .map(Path::new);
    if executable.and_then(launch_agent).as_ref() != Some(&current) {
        return Err("登录启动项名称冲突，已保留原文件。".into());
    }
    Ok(Some(current))
}

fn write_agent(path: &Path, job: Option<&Value>) -> Result<(), String> {
    let Some(job) = job else {
        return fs::remove_file(path).map_err(|_| "无法移除登录启动项。".into());
    };
    fs::create_dir_all(path.parent().ok_or("登录启动项目录无效。")?)
        .map_err(|_| "无法创建登录启动项目录。")?;
    let mut bytes = Vec::new();
    job.to_writer_xml(&mut bytes)
        .map_err(|_| "无法生成登录启动项。")?;
    crate::media::atomic_write(path, &bytes).map_err(|_| "无法保存登录启动项。".into())
}
