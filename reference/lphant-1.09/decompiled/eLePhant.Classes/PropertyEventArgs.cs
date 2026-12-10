using System;

namespace eLePhant.Classes;

public class PropertyEventArgs : EventArgs
{
	private string _key;

	private object _newValue;

	private object _oldValue;

	public string Key => _key;

	public object NewValue
	{
		get
		{
			return _newValue;
		}
		set
		{
			_newValue = value;
		}
	}

	public object OldValue => _oldValue;

	public PropertyEventArgs(string key, object oldValue, object newValue)
	{
		_key = key;
		_oldValue = oldValue;
		_newValue = newValue;
	}
}
