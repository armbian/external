<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <title>Armbian Config</title>
  <desc>The armbian-config menu: a dark window with a list of choices, one picked, and a gear over its corner, each piece with a hard shadow.</desc>
  <defs>
    <linearGradient id="main" x1="0" y1="0" x2="1" y2="1">
      <stop stop-color="{{ icon_main }}"/>
      <stop offset="1" stop-color="{{ icon_main_end }}"/>
    </linearGradient>
  </defs>
  <g transform="translate(256 256) scale(1.2) translate(-256 -256)">
    <!-- The window. -->
    <rect x="72" y="88" width="300" height="272" rx="22" fill="{{ icon_shadow }}" transform="translate(0 8)"/>
    <rect x="72" y="88" width="300" height="272" rx="22" fill="{{ icon_body }}" stroke="{{ icon_edge }}" stroke-width="3"/>
    <!-- The title bar. -->
    <rect x="96" y="110" width="96" height="14" rx="7" fill="{{ icon_mark }}"/>
    <!-- The menu: one row picked. -->
    <g fill="{{ icon_ink }}">
      <rect x="96" y="150" width="200" height="14" rx="7"/>
      <rect x="96" y="226" width="168" height="14" rx="7"/>
      <rect x="96" y="262" width="120" height="14" rx="7"/>
    </g>
    <rect x="86" y="180" width="244" height="30" rx="9" fill="url(#main)"/>
    <rect x="98" y="189" width="140" height="12" rx="6" fill="{{ icon_shadow }}"/>
    <!-- The gear. -->
    <path d="M327.6 268.6L330.9 245.4L365.1 245.4L368.4 268.6L389.7 277.4L408.5 263.4L432.6 287.5L418.6 306.3L427.4 327.6L450.6 330.9L450.6 365.1L427.4 368.4L418.6 389.7L432.6 408.5L408.5 432.6L389.7 418.6L368.4 427.4L365.1 450.6L330.9 450.6L327.6 427.4L306.3 418.6L287.5 432.6L263.4 408.5L277.4 389.7L268.6 368.4L245.4 365.1L245.4 330.9L268.6 327.6L277.4 306.3L263.4 287.5L287.5 263.4L306.3 277.4Z" fill="{{ icon_shadow }}" transform="translate(0 8)"/>
    <path d="M327.6 268.6L330.9 245.4L365.1 245.4L368.4 268.6L389.7 277.4L408.5 263.4L432.6 287.5L418.6 306.3L427.4 327.6L450.6 330.9L450.6 365.1L427.4 368.4L418.6 389.7L432.6 408.5L408.5 432.6L389.7 418.6L368.4 427.4L365.1 450.6L330.9 450.6L327.6 427.4L306.3 418.6L287.5 432.6L263.4 408.5L277.4 389.7L268.6 368.4L245.4 365.1L245.4 330.9L268.6 327.6L277.4 306.3L263.4 287.5L287.5 263.4L306.3 277.4Z" fill="url(#main)"/>
    <circle cx="348" cy="348" r="38" fill="{{ icon_body }}" stroke="{{ icon_edge }}" stroke-width="3"/>
  </g>
</svg>
