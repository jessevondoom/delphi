class Delphi < Formula
  desc "Terminal-first multi-agent working environment"
  homepage "https://github.com/jessevondoom/delphi"
  version "0.7.4"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.4/delphi-v0.7.4-aarch64-apple-darwin.tar.gz"
      sha256 "05079bb63ed25ffee0a0cfe358fbc3e7ef263b1809f5e9cd0ce26399509fd55b"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.4/delphi-v0.7.4-x86_64-apple-darwin.tar.gz"
      sha256 "71538b37eb581e0f2db105405cbe20aa1da0c7da64571ac10b0dfbb2bd2a4e14"
    end
  end
  on_linux do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.4/delphi-v0.7.4-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "fe852bfe4025ca7db73bf0b343840453f7977ac12d8e833a258ead6183aaadec"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.4/delphi-v0.7.4-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "4bc7ac930ed467144bbee444505d53d688ec5e22c9f1d9493ec8b6c1a4ebe97a"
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
