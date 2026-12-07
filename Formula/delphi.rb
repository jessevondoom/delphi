class Delphi < Formula
  desc "Terminal-first multi-agent working environment"
  homepage "https://github.com/jessevondoom/delphi"
  version "0.7.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.0/delphi-v0.7.0-aarch64-apple-darwin.tar.gz"
      sha256 "d694ebe1aef1d136b431d05dfd593ac1be5f253fe3219cac45ff1c1f19e206e9"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.0/delphi-v0.7.0-x86_64-apple-darwin.tar.gz"
      sha256 "4200424ae634232dfa7cc23d6c6c137d98f54c8388a3568b3e870c1580650128"
    end
  end
  on_linux do
    on_arm do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.0/delphi-v0.7.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "0bdad3c72d0ab9af98d2f7105454c732f8c28bccd111d9c1ac1bfa4e44ef8bc0"
    end
    on_intel do
      url "https://github.com/jessevondoom/delphi/releases/download/v0.7.0/delphi-v0.7.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "d1be630e77cb908d42575058bec0fe241ec95d09c2b86eee724aacd65d92c550"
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
