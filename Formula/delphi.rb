class Delphi < Formula
  desc "Terminal-first multi-agent working environment"
  homepage "https://github.com/jessevondoom/delphi"
  version "0.7.5"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.5/delphi-v0.7.5-aarch64-apple-darwin.tar.gz"
      sha256 "d2312a0637f2bd70eb65367fd60bbcfe9fb223842fd9a20adc0fee2bbdb0efc0"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.5/delphi-v0.7.5-x86_64-apple-darwin.tar.gz"
      sha256 "d7093e999d3895817ee2bc2b675d04ad4b7eaa6393e10e8918c7e8f1d7ae09d6"
    end
  end
  on_linux do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.5/delphi-v0.7.5-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "311acdf21e52ca5f9318e54a9df7d3cb461835f84ff6d96160445c7864a788ef"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.5/delphi-v0.7.5-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "8d3744037268c4786d4d7298f5eb0a45b9edc469e99ff0cd37405c9ce141b09c"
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
