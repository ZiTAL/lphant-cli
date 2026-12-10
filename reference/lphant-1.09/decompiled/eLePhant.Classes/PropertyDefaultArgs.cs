using System;

namespace eLePhant.Classes;

public class PropertyDefaultArgs : EventArgs
{
	private string _key;

	private object _value;

	public string Key => _key;

	public object Value
	{
		get
		{
			return _value;
		}
		set
		{
			_value = value;
		}
	}

	public PropertyDefaultArgs(string key, object value)
	{
		_key = key;
		_value = value;
	}
}
