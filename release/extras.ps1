# Sourced from prepare.ps1 after common paths and verified downloader are defined.
foreach($item in $native){
    if($item.id -notin 'sqlite','tsk','velo','hayabusa','chainsaw'){continue}
    $id=$item.id
    $dir="$Tools/$id/portable"
    New-Folder $dir
    $file="$Temp/$id.zip"
    if($id -eq 'velo'){$file="$Temp/velociraptor.exe.gz"}
    Get-Package $item.url $file $item.sha256
    Expand-Package $file $dir
    $exe=Get-ChildItem $dir -Filter $item.exe -Recurse -File|Select-Object -First 1
    if($id -eq 'velo' -and !$exe){
        $exe=Get-ChildItem $dir -File | Select-Object -First 1
        $exe=Rename-Item -LiteralPath $exe.FullName -NewName 'velociraptor.exe' -PassThru
    }
    # Include matching sources and notices separately from the runnable tree.
    $src="$Root/Sources"
    New-Folder $src
    Get-Package "https://codeload.github.com/$($item.repo)/zip/refs/tags/$($item.version)" "$src/$id-$($item.version).zip"
    if($id -ne 'tsk'){
        Get-Package "https://raw.githubusercontent.com/$($item.repo)/$($item.version)/$($item.license)" "$dir/LICENSE-upstream.txt"
    }
    Register-Tool $id $exe.FullName $item.version $item.release $item.sha256
}
Get-Package 'https://downloads.sourceforge.net/project/exiftool/exiftool-13.69_64.zip' "$Temp/exif.zip" '76A88A7BC13B0235B2D01F633CFB7964536EA9FE0DBAFC2382A382B7D52D1C04'
Expand-Package "$Temp/exif.zip" "$Tools/exif"
Rename-Item -LiteralPath "$Tools/exif/exiftool-13.69_64/exiftool(-k).exe" -NewName 'exiftool.exe'
Register-Tool exif "$Tools/exif/exiftool-13.69_64/exiftool.exe" '13.69' 0 '' $false
