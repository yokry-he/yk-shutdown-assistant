# 音效许可

`public/sounds/` 和各皮肤目录 `sounds/hello.ogg` / `hello.mp3` 里的音效都是本仓库用脚本合成的原创声音，不是取自现成素材库。

作者把这些文件以 [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) 贡献到公共领域。可以复制、修改和再分发，不必署名。

每个效果都有两份：

- `.ogg`：Opus，对应设计文档里的音效格式
- `.mp3`：给不解码 OGG 的系统网页视图用，尤其是 macOS 上的 WKWebView

播放器会先问当前页面能不能播 OGG，不能就改播 MP3。重新生成：

```bash
npm run gen:sounds
```
