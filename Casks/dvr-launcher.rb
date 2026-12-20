cask "dvr-launcher" do
  version "0.1.21"
  sha256 "011cefd3882095934bc8a551bd23e343f6867bea1333791d1cda5ede74892f49"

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
