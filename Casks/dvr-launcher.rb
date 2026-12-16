cask "dvr-launcher" do
  version "0.1.18"
  sha256 "c4c026d995b80a1f7ab9f1fb695e681b8a087b0af0c90998ee0ae91f6dbdba08"

  url "https://github.com/godfathermurphy/DVR-Launcher/releases/download/v#{version}/DVR-Launcher_#{version}_universal.dmg"
  name "DVR Launcher"
  desc "Community launcher for VIctory-based game projects"
  homepage "https://github.com/godfathermurphy/DVR-Launcher"

  livecheck do
    url :url
    strategy :github_latest
  end

  auto_updates true
  depends_on macos: ">= :ventura"

  app "DVR Launcher.app"

  zap trash: [
    "~/Library/Application Support/DVR Launcher",
    "~/Library/Caches/com.drunkvibes.dvrlauncher",
    "~/Library/Saved Application State/com.drunkvibes.dvrlauncher.savedState",
    "~/Library/WebKit/com.drunkvibes.dvrlauncher",
  ]
end
