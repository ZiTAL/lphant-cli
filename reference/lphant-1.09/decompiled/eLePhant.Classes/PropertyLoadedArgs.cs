using System;

namespace eLePhant.Classes;

public class PropertyLoadedArgs : EventArgs
{
	private string _version;

	public string Version => _version;

	public PropertyLoadedArgs(string version)
	{
		_version = version;
	}
}
