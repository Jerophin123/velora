cask "velora" do
  arch arm: "aarch64", intel: "x64"

  version "1.0.0"
  sha256 arm:   "b808983ca4a38d61db351423f7f43eb01e477680f49c2bd102fc4d1a3fdefde2",
         intel: "779387f3315668900d124c1d8d3753e6535a9c41307a3de99df565d7145179f1"

  url "https://github.com/Jerophin123/velora/releases/download/v#{version}/VELORA_#{version}_#{arch}.dmg"
  name "VELORA"
  desc "Email client with local storage and offline access"
  homepage "https://github.com/Jerophin123/velora"

  auto_updates true
  depends_on macos: ">= :sonoma"

  app "VELORA.app"

  caveats do
    <<~EOS
      VELORA 1.0.0 is ad hoc signed and has no Apple notarisation.
      macOS may block the first launch.
    EOS
  end
end
