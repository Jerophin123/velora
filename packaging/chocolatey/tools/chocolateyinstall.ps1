$ErrorActionPreference = 'Stop'
$arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
switch ($arch) {
    'AMD64' {
        $platform = 'x64'
        $hash = 'e2318ea05c294f0bdee5830bd8b65fc25c98ad164e3ac0346fafd73bb7eb9b2b'
    }
    'ARM64' {
        $platform = 'arm64'
        $hash = '07d8a06c8e0de70beeb7f47c7ab8c334c0c456c100d2ed103c73f8c920af9b0f'
    }
    default { throw 'VELORA requires x64 or ARM64 Windows.' }
}
$packageArgs = @{
    packageName = $env:ChocolateyPackageName
    fileType = 'msi'
    url = "https://github.com/Jerophin123/velora/releases/download/v1.0.0/VELORA_1.0.0_${platform}_en-US.msi"
    checksum = $hash
    checksumType = 'sha256'
    silentArgs = '/qn /norestart'
    validExitCodes = @(0, 1641, 3010)
}
Install-ChocolateyPackage @packageArgs
