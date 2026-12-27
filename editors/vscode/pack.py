#!/usr/bin/env python3
"""Makes colibri-<version>.vsix, the file that VS Code installs: python3 pack.py [file.vsix]
It is a zip with the extension, two small descriptions, and the translations of languages/ in the
files that VS Code wants. Nothing is published."""

import json
import re
import sys
import zipfile
from pathlib import Path
from xml.sax.saxutils import escape, quoteattr

HERE = Path(__file__).resolve().parent
FILES = ["README.md", "icon.png", "icon.svg", "language.json", "snippets.json", "syntaxes/colibri.json",
         "words.json", "extension.js", "coli.js", "outline.js", "suggest.js"]
LICENSE = HERE.parent.parent / "LICENSE"
LANGUAGES = HERE.parent.parent / "languages"
TYPES = {"json": "application/json", "js": "application/javascript", "md": "text/markdown", "png": "image/png",
         "svg": "image/svg+xml", "txt": "text/plain", "vsixmanifest": "text/xml"}


def manifest(p):
    link = p["repository"]["url"]
    properties = {
        "Microsoft.VisualStudio.Code.Engine": p["engines"]["vscode"],
        "Microsoft.VisualStudio.Code.ExtensionDependencies": "",
        "Microsoft.VisualStudio.Code.ExtensionPack": "",
        "Microsoft.VisualStudio.Code.ExtensionKind": "workspace",
        "Microsoft.VisualStudio.Code.LocalizedLanguages": "",
        "Microsoft.VisualStudio.Code.ExecutesCode": "true",
        "Microsoft.VisualStudio.Services.Links.Source": link + ".git",
        "Microsoft.VisualStudio.Services.Links.GitHub": link + ".git",
        "Microsoft.VisualStudio.Services.Links.Support": p["bugs"]["url"],
        "Microsoft.VisualStudio.Services.Links.Learn": p["homepage"],
        "Microsoft.VisualStudio.Services.Branding.Color": p["galleryBanner"]["color"],
        "Microsoft.VisualStudio.Services.Branding.Theme": p["galleryBanner"]["theme"],
        "Microsoft.VisualStudio.Services.GitHubFlavoredMarkdown": "true",
        "Microsoft.VisualStudio.Services.Content.Pricing": "Free",
    }
    lines = "\n".join(f"      <Property Id={quoteattr(k)} Value={quoteattr(v)} />" for k, v in properties.items())
    tags = ",".join(p["keywords"] + ["snippet", "__ext_coli"])
    return f"""<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011" xmlns:d="http://schemas.microsoft.com/developer/vsx-schema-design/2011">
  <Metadata>
    <Identity Language="en-US" Id={quoteattr(p["name"])} Version={quoteattr(p["version"])} Publisher={quoteattr(p["publisher"])} />
    <DisplayName>{escape(p["displayName"])}</DisplayName>
    <Description xml:space="preserve">{escape(p["description"])}</Description>
    <Tags>{escape(tags)}</Tags>
    <Categories>{escape(",".join(p["categories"]))}</Categories>
    <GalleryFlags>Public</GalleryFlags>
    <Properties>
{lines}
    </Properties>
    <License>extension/LICENSE.txt</License>
    <Icon>extension/icon.png</Icon>
  </Metadata>
  <Installation>
    <InstallationTarget Id="Microsoft.VisualStudio.Code" />
  </Installation>
  <Dependencies />
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true" />
    <Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true" />
    <Asset Type="Microsoft.VisualStudio.Services.Content.License" Path="extension/LICENSE.txt" Addressable="true" />
    <Asset Type="Microsoft.VisualStudio.Services.Icons.Default" Path="extension/icon.png" Addressable="true" />
  </Assets>
</PackageManifest>
"""


def translations():
    """{"fr": {"There is no coli at {0}": "Il n'y a pas de coli à {0}"}}"""
    out = {}
    for file in sorted(LANGUAGES.glob("*.txt")):
        words, title, key = out.setdefault(file.stem, {}), "", ""
        for line in file.read_text(encoding="utf-8").splitlines():
            if line.startswith("== "):
                title = line.strip("= ")
            elif not line.startswith("    "):
                key = line
            elif title == "editor":
                holes = re.findall(r"\{([a-z]+\d*)\}", key)
                number = lambda t: re.sub(r"\{([a-z]+\d*)\}", lambda m: "{%d}" % holes.index(m[1]), t)
                words[number(key)] = number(line[4:])
    return {name: words for name, words in out.items() if words}


def translated(package, languages):
    """package.json with "%1%" instead of its texts, and the files that have these texts."""
    texts = []

    def walk(x):
        if isinstance(x, list):
            return [walk(y) for y in x]
        if isinstance(x, dict):
            return {k: walk(v) for k, v in x.items()}
        if any(x in words for words in languages.values() if isinstance(x, str)):
            texts.append(x)
            return f"%{len(texts)}%"
        return x

    show = lambda x: json.dumps(x, ensure_ascii=False, indent=2).encode()
    parts = [("package.json", show(walk({**package, "l10n": "./l10n"})))]
    parts.append(("package.nls.json", show({f"{i}": t for i, t in enumerate(texts, 1)})))
    for name, words in languages.items():
        parts.append((f"package.nls.{name}.json", show({f"{i}": words.get(t, t) for i, t in enumerate(texts, 1)})))
        parts.append((f"l10n/bundle.l10n.{name}.json", show(words)))
    return parts


def content_types():
    lines = "".join(f'<Default Extension=".{end}" ContentType="{kind}" />' for end, kind in TYPES.items())
    return f'<?xml version="1.0" encoding="utf-8"?>\n<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">{lines}</Types>\n'


def main():
    package = json.loads((HERE / "package.json").read_text(encoding="utf-8"))
    out = Path(sys.argv[1] if len(sys.argv) > 1 else f"colibri-{package['version']}.vsix")
    parts = [("extension.vsixmanifest", manifest(package).encode()), ("[Content_Types].xml", content_types().encode())]
    parts += [(f"extension/{name}", data) for name, data in translated(package, translations())]
    parts += [(f"extension/{f}", (HERE / f).read_bytes()) for f in FILES]
    parts.append(("extension/LICENSE.txt", LICENSE.read_bytes()))
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in parts:
            # always the same date: the same files give the same package
            z.writestr(zipfile.ZipInfo(name, (2020, 1, 1, 0, 0, 0)), data, zipfile.ZIP_DEFLATED)
    print(f"made {out} ({out.stat().st_size // 1024} KB)")


if __name__ == "__main__":
    main()
