class Delphi < Formula
  desc "Terminal-first multi-agent working environment"
  homepage "https://github.com/jessevondoom/delphi"
  version "0.7.1"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.1/delphi-v0.7.1-aarch64-apple-darwin.tar.gz"
      sha256 "977043904f83b973140bb67f98c0734fc20e5102c4974115c082268c0477fe88"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.1/delphi-v0.7.1-x86_64-apple-darwin.tar.gz"
      sha256 "3e9945b7e55ffc673a975457c9303e12065737e3f5fb66135a30c49ab610f7ad"
    end
  end
  on_linux do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.1/delphi-v0.7.1-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "8df5bd5704a900b7fc0f27b47d498ebde03d5b39ea96d015de5ff48570b22501"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.1/delphi-v0.7.1-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "c3c243f399f5f811d70c0fc003e9e5aeb9f5934f3f448553d80d0488e5cfdc9d"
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
