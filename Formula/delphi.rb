class Delphi < Formula
  desc "Terminal-first multi-agent working environment"
  homepage "https://github.com/jessevondoom/delphi"
  version "0.7.3"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.3/delphi-v0.7.3-aarch64-apple-darwin.tar.gz"
      sha256 "8f894139d96602c1517b78e73040bea06494fc2cf3005e49fe79ee440d2ad90c"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.3/delphi-v0.7.3-x86_64-apple-darwin.tar.gz"
      sha256 "18bef9a730f083550ab4986c344c944930dce9f22450b567fb2f57e4cfa34726"
    end
  end
  on_linux do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.3/delphi-v0.7.3-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "f812c4a81f4f968ac6f65d30aede3837f39bd7d6c19863dd576915e2b04aa22b"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.3/delphi-v0.7.3-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "f8c4aa4e1daa383c7f95d18081a3d9057ba5ce5150c8a4de851b2f10ff6300b8"
    end
  end

  def install
    bin.install "delphi", "delphi-ui"
    # The desktop app (specs/122), on macOS: kept in the prefix; the caveats say how to link it.
    prefix.install "Delphi.app" if OS.mac? && File.directory?("Delphi.app")
  end

  def caveats
    s = <<~EOS
      The Delphi plugin for Claude Code and Copilot CLI runs ~/.local/bin/delphi.
      Link it once (`delphi connect claude-code` offers to do this for you):
        mkdir -p ~/.local/bin && ln -s #{HOMEBREW_PREFIX}/bin/delphi ~/.local/bin/delphi
    EOS
    if OS.mac?
      s += <<~EOS
        The desktop app is in #{opt_prefix}/Delphi.app. Link it where `delphi app` looks:
          mkdir -p ~/Applications && ln -sfn #{opt_prefix}/Delphi.app ~/Applications/Delphi.app
      EOS
    end
    s
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/delphi --version")
  end
end
