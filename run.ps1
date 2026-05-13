$Executable = Join-Path -Path $PSScriptRoot -ChildPath "target\release\git-repo.exe"

# Execute the binary and pass all arguments (@args is the equivalent of "$@")
& $Executable @args