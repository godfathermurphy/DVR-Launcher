cask "dvr-launcher" do
  version "0.1.7"
  sha256 "d01c451a71c485aa73e4fbba76dbba706b709e78b61d342356d37ff5794bea3b"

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
