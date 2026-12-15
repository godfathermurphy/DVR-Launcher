cask "dvr-launcher" do
  version "0.1.13"
  sha256 "bf7b04bd713d834c88e588a4941e23ca5a0440618b8f7452312bf09906d53c12"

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
