//! Windows 上给 exe 嵌入图标和版本信息；其他平台什么都不做。

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "Slice")
            .set("FileDescription", "文件切割与拼装");
        if let Err(e) = res.compile() {
            println!("cargo:warning=无法嵌入图标：{e}");
        }
    }
}
