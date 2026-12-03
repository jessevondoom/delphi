class Delphi < Formula
  desc "Terminal-first multi-agent working environment"
  homepage "https://github.com/jessevondoom/delphi"
  version "0.6.8"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.6.8/delphi-v0.6.8-aarch64-apple-darwin.tar.gz"
      sha256 "97922718866375ab45b6ce1f921c990be4bcc0582a2be80cad34a74ee0a0ea82"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.6.8/delphi-v0.6.8-x86_64-apple-darwin.tar.gz"
      sha256 "d728359ddc768c7bc23806958986c582f0b71e2a02374d7d61703765c0b03956"
    end
  end
  on_linux do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.6.8/delphi-v0.6.8-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "ee5f9f3f98f2942cc42e4b0395408809ae10eb7429994481680e118c12f7d69a"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.6.8/delphi-v0.6.8-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "6e193e166c66ebffde1e7fc9fcf8e0fd3836c180265584be884cffb99136cd1b"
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
