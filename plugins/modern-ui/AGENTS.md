# Aesthetics reference

Canonical plugin source and generator: /data/rcl/rcl-plugins-aesthetics.
Repository: https://github.com/jamie-legg/rcl-plugins (ellis/aesthetics-plugin).
Copy validated package files from that repository; do not regenerate the old
combined competitive plugin over this directory. The reference client is
37715/retrocycles, og-0.2.9-ui, 7eb28e1d69f1f85f46f11c02a709e96c961b15bc.

Keep source assets, typography, layout, motion, galleries and three sound modes.
No account/profile/leaderboard/queue routes or web access in modern-ui. Plugin
management belongs in settings outside games, never in the pause menu. API 6
is required; do not advertise compatibility with older executables. Keep the
unmodified stock appearance when the plugin is disabled. Test packaged files,
actual screens, live preference changes and frame budgets before publishing.

0.4.1 includes the source scoreboard without K/D, no visual explosions, larger
menu typography, modern sound balance and the camera minimap toggle.

0.4.2 uses semantic graphics selectors and a fresh-client 360 FPS default.
