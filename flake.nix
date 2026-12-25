{
  inputs.nixpkgs.url = "https://channels.nixos.org/nixos-unstable/nixexprs.tar.xz";

  outputs =
    { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;
    in
    {
      packages = lib.genAttrs lib.systems.flakeExposed (
        system: with nixpkgs.legacyPackages.${system}; {
          default = rustPlatform.buildRustPackage {
            name = "tsoping";
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            nativeBuildInputs = [ pkg-config ];
            buildInputs = [
              aws-lc # For HTTPS
              sqlite
            ];
            meta.mainProgram = "tsoping";
          };
        }
      );

      nixosModules.default = import ./module.nix self;
    };
}
