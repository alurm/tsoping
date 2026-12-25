self:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  tsoping = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
in
{
  options.services.tsoping.enable = lib.mkEnableOption "Tsoping";

  config = lib.mkIf config.services.tsoping.enable {
    # For `tsoping post`
    environment.systemPackages = [ tsoping ];

    systemd.services.tsoping = {
      wantedBy = [ "multi-user.target" ];
      wants = [ "network-online.target" ];
      after = [ "network-online.target" ];
      serviceConfig = {
        ExecStart = lib.getExe tsoping;
        Restart = "always";
        RestartSec = 60;
        DynamicUser = true;
        StateDirectory = "tsoping";
        StateDirectoryMode = "0700";
        WorkingDirectory = "/var/lib/tsoping";
        UMask = "0077";
      };
    };
  };
}
