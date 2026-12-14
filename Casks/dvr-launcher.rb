cask "dvr-launcher" do
  version "0.1.8"
  sha256 "cfe884cc9f74563f4c51515099b0a17c14b9e552875333817f47cc3cc6b2a5d6"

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
