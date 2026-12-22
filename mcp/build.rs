fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");
    #[cfg(windows)]
    tauri_winres::WindowsResource::new()
        .set("ProductName", "ZMail MCP")
        .set("FileDescription", "ZMail MCP server")
        .set("OriginalFilename", "zmail-mcp.exe")
        .compile()?;
    Ok(())
}
