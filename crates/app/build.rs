fn main() {
    licencias();
    #[cfg(windows)]
    windows();
}

/// La lista que arma `herramientas/licencias.py`, para llevarla dentro. Sin `BURBUJA_LICENCIAS` va vacía.
fn licencias() {
    println!("cargo:rerun-if-env-changed=BURBUJA_LICENCIAS");
    let lista = std::env::var_os("BURBUJA_LICENCIAS").map(|ruta| {
        println!("cargo:rerun-if-changed={}", ruta.display());
        std::fs::read(&ruta).expect("BURBUJA_LICENCIAS no se puede leer")
    });
    let sale = std::env::var_os("OUT_DIR").expect("cargo siempre dice OUT_DIR");
    std::fs::write(
        std::path::Path::new(&sale).join("licencias.txt"),
        lista.unwrap_or_default(),
    )
    .expect("no se pudo escribir en OUT_DIR");
}

/// Icono, versión y manifiesto del ejecutable.
#[cfg(windows)]
fn windows() {
    const ICONO: &str = "recursos/icono.ico";
    println!("cargo:rerun-if-changed={ICONO}");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // Las DLL, solo de System32: nadie puede colar una dejándola en la carpeta de Descargas, junto al programa.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    let mut r = winresource::WindowsResource::new();
    if std::path::Path::new(ICONO).exists() {
        r.set_icon(ICONO);
    }
    let descargado = format!("{}.exe", comun::NOMBRE.replace(' ', "-"));
    for (que, valor) in [
        ("ProductName", comun::NOMBRE),
        ("FileDescription", comun::NOMBRE),
        ("InternalName", "burbuja"),
        ("OriginalFilename", &*descargado),
        ("CompanyName", comun::AUTOR),
        ("LegalCopyright", "Licencia MIT"),
    ] {
        r.set(que, valor);
    }
    // Sin permisos de administrador: solo el ayudante de la tarjeta los pide, y lo hace la persona al abrir una burbuja.
    r.set_manifest(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
  </windowsSettings></application>
</assembly>"#,
    );
    // Para trabajar sirve igual sin icono. Lo que se publica no puede ir sin manifiesto.
    if let Err(e) = r.compile() {
        assert!(
            std::env::var("PROFILE").as_deref() != Ok("release"),
            "el ejecutable iría sin icono ni manifiesto: {e}"
        );
        println!("cargo:warning=el ejecutable va sin icono ni manifiesto: {e}");
    }
}
