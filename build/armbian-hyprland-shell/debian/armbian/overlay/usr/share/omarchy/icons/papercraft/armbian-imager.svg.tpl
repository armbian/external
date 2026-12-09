<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <title>Armbian Imager</title>
  <desc>An SD card with its contacts, an image going onto it with an arrow, each piece with a hard shadow.</desc>
  <defs>
    <linearGradient id="main" x1="0" y1="0" x2="1" y2="1">
      <stop stop-color="{{ icon_main }}"/>
      <stop offset="1" stop-color="{{ icon_main_end }}"/>
    </linearGradient>
  </defs>
  <g transform="translate(256 256) scale(1.2) translate(-256 -256)">
    <!-- The card, its corner cut. -->
    <path d="M150 96H312L376 160V400Q376 416 360 416H150Q134 416 134 400V112Q134 96 150 96Z" fill="{{ icon_shadow }}" transform="translate(0 8)"/>
    <path d="M150 96H312L376 160V400Q376 416 360 416H150Q134 416 134 400V112Q134 96 150 96Z" fill="{{ icon_body }}" stroke="{{ icon_edge }}" stroke-width="3"/>
    <!-- The contacts. -->
    <g fill="{{ icon_mark }}">
      <rect x="164" y="120" width="20" height="52" rx="6"/>
      <rect x="200" y="120" width="20" height="52" rx="6"/>
      <rect x="236" y="120" width="20" height="52" rx="6"/>
      <rect x="272" y="120" width="20" height="52" rx="6"/>
    </g>
    <!-- The image goes onto the card. -->
    <path d="M226 214H286V294H326L256 372L186 294H226Z" fill="{{ icon_shadow }}" transform="translate(0 8)"/>
    <path d="M226 214H286V294H326L256 372L186 294H226Z" fill="url(#main)"/>
  </g>
</svg>
