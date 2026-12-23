import sys
p = "src-tauri/gen/android/app/src/main/AndroidManifest.xml"
xml = open(p).read()
if 'android:extractNativeLibs' not in xml:
    xml = xml.replace('<application', '<application\n        android:extractNativeLibs="true"', 1)
perms = (
    '    <uses-permission android:name="android.permission.FOREGROUND_SERVICE" />\n'
    '    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_SPECIAL_USE" />\n'
    '    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />\n'
)
if 'FOREGROUND_SERVICE' not in xml:
    xml = xml.replace('<application', perms + '    <application', 1)
svc = (
    '        <service\n'
    '            android:name=".AetherVpnService"\n'
    '            android:permission="android.permission.BIND_VPN_SERVICE"\n'
    '            android:exported="false"\n'
    '            android:foregroundServiceType="specialUse">\n'
    '            <intent-filter>\n'
    '                <action android:name="android.net.VpnService" />\n'
    '            </intent-filter>\n'
    '        </service>\n'
    '    </application>'
)
if 'AetherVpnService' not in xml:
    xml = xml.replace('</application>', svc, 1)
open(p, "w").write(xml)
print("Patched AndroidManifest.xml successfully.")
