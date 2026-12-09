<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <title>Files</title>
  <desc>A folder with a sheet of paper in it, its front open, each piece with a hard shadow.</desc>
  <defs>
    <linearGradient id="main" x1="0" y1="0" x2="1" y2="1">
      <stop stop-color="{{ icon_main }}"/>
      <stop offset="1" stop-color="{{ icon_main_end }}"/>
    </linearGradient>
  </defs>
  <g transform="translate(256 256) scale(1.2) translate(-256 -256)">
    <!-- The back of the folder, with its tab. -->
    <path d="M100 128Q100 112 116 112H204L232 140H396Q412 140 412 156V384Q412 400 396 400H116Q100 400 100 384Z" fill="{{ icon_shadow }}" transform="translate(0 8)"/>
    <path d="M100 128Q100 112 116 112H204L232 140H396Q412 140 412 156V384Q412 400 396 400H116Q100 400 100 384Z" fill="{{ icon_body }}" stroke="{{ icon_edge }}" stroke-width="3"/>
    <!-- A sheet in the folder. -->
    <rect x="140" y="164" width="232" height="120" rx="10" fill="{{ icon_ink }}"/>
    <g fill="{{ icon_shadow }}">
      <rect x="164" y="184" width="120" height="12" rx="6"/>
      <rect x="164" y="208" width="168" height="12" rx="6"/>
    </g>
    <!-- The front. -->
    <path d="M100 236Q100 220 116 220H396Q412 220 412 236V384Q412 400 396 400H116Q100 400 100 384Z" fill="{{ icon_shadow }}" transform="translate(0 8)"/>
    <path d="M100 236Q100 220 116 220H396Q412 220 412 236V384Q412 400 396 400H116Q100 400 100 384Z" fill="url(#main)"/>
    <rect x="216" y="252" width="80" height="14" rx="7" fill="{{ icon_mark }}"/>
  </g>
</svg>
