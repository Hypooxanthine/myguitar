# A zoomed page is rendered whole up to 4096 pixels, and sharp where it is seen

At the top of the Zoom ladder, the whole page needs more pixels than we render at once: 800 % of Whole page for a portrait page on a 1920-pixel screen at 150 % scaling is about 8500 × 12000 pixels, over 400 MB in RGBA. So the UI shows the whole page rendered at most 4096 pixels a side (`Size::MAX`) and scaled up by CSS. Once scrolling or zooming settles, it asks `score://` for only the visible region at full resolution (`?pageWidth=&left=&top=&width=&height=`) and lays it over the page. The `Pdf` port gains `render_region`; PDFium renders the page offset into a bitmap the size of the region, so it only computes what lands there. The cost is one more image request after each move, and a blurry page for a moment while it renders. In return, memory per request stays bounded by `Size::MAX` whatever the Zoom, and the page is sharp at every Zoom on the ladder.

## Considered Options

- **Capping the render at 4096 pixels and scaling up by CSS only**: simple, but blurry from about 150 % on a large screen, where tablature digits matter most.
- **Rendering the whole page at the Zoom**: sharp everywhere and no request on scroll, but hundreds of MB per page at the top of the ladder.
- **Lowering the top of the ladder until the page fits in 4096 pixels**: the ladder would then depend on the screen.
- **Tiles at fixed positions, cached in the UI**: smoother scrolling across large moves, but a tile grid, a cache and its invalidation for a page that is mostly read from top to bottom.
