{ pkgs ? import <nixpkgs> {} }:
let
  inherit (pkgs) lib;
  runtimeLibraries = with pkgs; [ libGL libxkbcommon wayland libx11 libxcursor libxrandr libxi ];
in pkgs.rustPlatform.buildRustPackage {
  pname = "erlu-dfd";
  version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package.version;
  src = lib.cleanSourceWith {
    src = ./.;
    filter = path: type:
      lib.cleanSourceFilter path type
      && !(builtins.elem (builtins.baseNameOf path) [ "target" "dist" "tmp" "output" "__pycache__" "node_modules" ".tools" "test-results" "playwright-report" ]);
  };
  cargoLock.lockFile = ./Cargo.lock;
  nativeBuildInputs = with pkgs; [ pkg-config makeWrapper ];
  buildInputs = runtimeLibraries;
  cargoBuildFlags = [ "-p" "erlu-dfd" ];
  cargoTestFlags = [ "-p" "erlu-core" ];
  postInstall = ''
    install -Dm644 -t $out/share/licenses/erlu-dfd LICENSE NOTICE assets/fonts/LICENSE-*.txt
    wrapProgram $out/bin/erlu-dfd --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath runtimeLibraries}
    install -Dm644 packaging/linux/erlu-dfd-editor.desktop $out/share/applications/erlu-dfd.desktop
    install -Dm644 packaging/linux/dfd.xml $out/share/mime/packages/erlu-dfd.xml
    install -Dm644 assets/icons/erlu.svg $out/share/icons/hicolor/scalable/apps/erlu-dfd.svg
  '';
  meta = with lib; {
    description = "erlu DFD editor";
    license = licenses.asl20;
    mainProgram = "erlu-dfd";
    platforms = platforms.linux ++ platforms.darwin;
  };
}
