import { darkTheme, type GlobalThemeOverrides } from 'naive-ui';

export const HERMOD_ACCENT = {
  light: '#276A56',
  lightHover: '#1F5747',
  lightPressed: '#174437',
  lightTint: 'rgba(39, 106, 86, 0.10)',
  lightBorder: 'rgba(39, 106, 86, 0.28)',
  dark: '#4DB896',
  darkHover: '#63C6A6',
  darkPressed: '#399E7F',
  darkTint: 'rgba(77, 184, 150, 0.14)',
  darkBorder: 'rgba(77, 184, 150, 0.34)',
} as const;

export function getNaiveTheme(isDark: boolean) {
  return isDark ? darkTheme : null;
}

export function getNaiveThemeOverrides(isDark: boolean): GlobalThemeOverrides {
  const accent = isDark ? HERMOD_ACCENT.dark : HERMOD_ACCENT.light;
  const hover = isDark ? HERMOD_ACCENT.darkHover : HERMOD_ACCENT.lightHover;
  const pressed = isDark ? HERMOD_ACCENT.darkPressed : HERMOD_ACCENT.lightPressed;

  return {
    common: {
      fontFamily:
        '"Segoe UI Variable", "Segoe UI", "Microsoft YaHei UI", "PingFang SC", "Noto Sans SC", system-ui, -apple-system, sans-serif',
      fontFamilyMono: '"Cascadia Mono", "Consolas", "SFMono-Regular", monospace',
      primaryColor: accent,
      primaryColorHover: hover,
      primaryColorPressed: pressed,
      primaryColorSuppl: accent,
      borderRadius: '6px',
      borderRadiusSmall: '4px',
      cardColor: isDark ? 'rgba(42, 47, 45, 0.78)' : 'rgba(255, 255, 255, 0.82)',
      modalColor: isDark ? '#252A28' : '#FFFFFF',
      popoverColor: isDark ? '#2A302D' : '#FFFFFF',
      inputColor: isDark ? 'rgba(255, 255, 255, 0.05)' : 'rgba(255, 255, 255, 0.85)',
      borderColor: isDark ? 'rgba(255, 255, 255, 0.09)' : 'rgba(0, 0, 0, 0.08)',
      textColorBase: isDark ? '#F3F5F4' : '#18201D',
      textColor1: isDark ? '#F3F5F4' : '#18201D',
      textColor2: isDark ? '#C7D1CD' : '#414D49',
      textColor3: isDark ? '#8D9A95' : '#63716C',
    },
    Input: {
      borderRadius: '6px',
      border: isDark ? '1px solid rgba(255,255,255,0.12)' : '1px solid rgba(0,0,0,0.12)',
      borderHover: `1px solid ${accent}`,
      borderFocus: `1px solid ${accent}`,
      boxShadowFocus: `0 0 0 1px ${accent}`,
    },
    Select: {
      peers: {
        InternalSelection: {
          borderRadius: '6px',
          border: isDark ? '1px solid rgba(255,255,255,0.12)' : '1px solid rgba(0,0,0,0.12)',
          borderActive: `1px solid ${accent}`,
          borderFocus: `1px solid ${accent}`,
          borderHover: `1px solid ${accent}`,
          boxShadowActive: `0 0 0 1px ${accent}`,
          boxShadowFocus: `0 0 0 1px ${accent}`,
        },
      },
    },
    Modal: {
      borderRadius: '10px',
    },
    Dialog: {
      borderRadius: '10px',
    },
    Card: {
      borderRadius: '8px',
    },
    Button: {
      borderRadiusMedium: '6px',
      borderRadiusSmall: '5px',
      borderRadiusLarge: '6px',
    },
  };
}
