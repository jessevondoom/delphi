class Delphi < Formula
  desc "Terminal-first multi-agent working environment"
  homepage "https://github.com/jessevondoom/delphi"
  version "0.7.2"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.2/delphi-v0.7.2-aarch64-apple-darwin.tar.gz"
      sha256 "119f404ca52fa5984d907c8bf84dc6347188b525f3ae97a06b71f3782a6a5f34"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.2/delphi-v0.7.2-x86_64-apple-darwin.tar.gz"
      sha256 "43bc15316ab92a8ee3b1db2b644aef31c267823f954e99bf6eb93b6446be635e"
    end
  end
  on_linux do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.2/delphi-v0.7.2-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "9434a5d09e5547ae2b3b8eb7f734873d4b874f8fb08d372cdfb28c3fa445585e"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.2/delphi-v0.7.2-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "3a729dc5f75819bf2a308fa68ae0d589192bfeb93b41273bd939c5f4b942413a"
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
