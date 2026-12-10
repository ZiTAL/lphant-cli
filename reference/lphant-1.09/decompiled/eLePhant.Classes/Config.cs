using System;
using System.Collections;
using System.IO;
using System.Text;
using System.Xml;

namespace eLePhant.Classes;

public class Config
{
	public delegate void PropertyEventHandler(object sender, PropertyEventArgs e);

	public delegate void PropertyDefaultHandler(object sender, PropertyDefaultArgs e);

	public delegate void PropertyLoadedHandler(object sender, PropertyLoadedArgs e);

	protected Hashtable _preferences = new Hashtable();

	protected ArrayList _runtimePrefs = new ArrayList();

	protected string _configDirectory;

	protected string _fileName;

	protected string _version;

	protected string _currentversion;

	protected string _xmlRootNode;

	public string PropertyFileName
	{
		get
		{
			return _fileName;
		}
		set
		{
			if (_fileName != value)
			{
				_fileName = value;
			}
		}
	}

	public string ConfigDirectory
	{
		get
		{
			return _configDirectory;
		}
		set
		{
			if (_configDirectory != value)
			{
				_configDirectory = value;
			}
		}
	}

	public string Version
	{
		get
		{
			return _version;
		}
		set
		{
			_version = value;
		}
	}

	public event PropertyEventHandler PropertyChanged;

	public event PropertyDefaultHandler PropertyDefaults;

	public event PropertyLoadedHandler PropertyLoaded;

	public Config()
	{
		_xmlRootNode = "lphant";
		_version = "0.1";
	}

	public Config(string directory, string file)
	{
		_xmlRootNode = "lphant";
		_version = "0.1";
		_configDirectory = directory;
		_fileName = file;
	}

	public Config(string directory, string file, string version)
	{
		_xmlRootNode = "lphant";
		_version = version;
		_configDirectory = directory;
		_fileName = file;
	}

	public Config(string directory, string file, string version, string rootNodeName)
	{
		_xmlRootNode = rootNodeName;
		_version = version;
		_configDirectory = directory;
		_fileName = file;
	}

	public void LoadProperties()
	{
		if (_configDirectory != "" && !Directory.Exists(_configDirectory))
		{
			Directory.CreateDirectory(_configDirectory);
		}
		LoadPropertiesFromStream(Path.Combine(_configDirectory, _fileName));
	}

	public void SaveProperties()
	{
		if (_configDirectory != "" && !Directory.Exists(_configDirectory))
		{
			Directory.CreateDirectory(_configDirectory);
		}
		WritePropertiesToFile(Path.Combine(_configDirectory, _fileName));
	}

	protected bool LoadPropertiesFromStream(string filename)
	{
		//IL_0000: Unknown result type (might be due to invalid IL or missing references)
		//IL_0006: Expected O, but got Unknown
		try
		{
			XmlDocument val = new XmlDocument();
			val.Load(filename);
			_currentversion = ((XmlNode)((XmlNode)val.DocumentElement).Attributes["version"]).InnerText;
			SetValueFromXmlElement(((XmlNode)val.DocumentElement)["properties"]);
		}
		catch (Exception)
		{
			return false;
		}
		OnPropertyLoaded(new PropertyLoadedArgs(_currentversion));
		return true;
	}

	protected void WritePropertiesToFile(string fileName)
	{
		//IL_0008: Unknown result type (might be due to invalid IL or missing references)
		//IL_000e: Expected O, but got Unknown
		lock (this)
		{
			try
			{
				XmlDocument val = new XmlDocument();
				val.LoadXml("<?xml version=\"1.0\"?>\n<" + _xmlRootNode + " version = \"" + _version + "\" />");
				((XmlNode)val.DocumentElement).AppendChild((XmlNode)(object)ToXmlElement(val));
				val.Save(Path.Combine(_configDirectory, _fileName));
			}
			catch (Exception)
			{
			}
		}
	}

	protected void SetValueFromXmlElement(XmlElement element)
	{
		//IL_012d: Unknown result type (might be due to invalid IL or missing references)
		//IL_0133: Expected O, but got Unknown
		//IL_04d6: Unknown result type (might be due to invalid IL or missing references)
		//IL_04dd: Expected O, but got Unknown
		XmlNodeList childNodes = ((XmlNode)element).ChildNodes;
		foreach (XmlElement item in childNodes)
		{
			XmlElement val = item;
			if (!(((XmlNode)val).Name == "property"))
			{
				continue;
			}
			try
			{
				switch (((XmlNode)((XmlNode)val).Attributes["type"]).InnerText)
				{
				case "byte":
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = byte.Parse(((XmlNode)((XmlNode)val).Attributes["value"]).InnerText);
					break;
				case "int":
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = int.Parse(((XmlNode)((XmlNode)val).Attributes["value"]).InnerText);
					break;
				case "uint":
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = uint.Parse(((XmlNode)((XmlNode)val).Attributes["value"]).InnerText);
					break;
				case "bool":
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = bool.Parse(((XmlNode)((XmlNode)val).Attributes["value"]).InnerText);
					break;
				case "short":
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = short.Parse(((XmlNode)((XmlNode)val).Attributes["value"]).InnerText);
					break;
				case "ushort":
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = ushort.Parse(((XmlNode)((XmlNode)val).Attributes["value"]).InnerText);
					break;
				case "float":
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = float.Parse(((XmlNode)((XmlNode)val).Attributes["value"]).InnerText);
					break;
				case "long":
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = long.Parse(((XmlNode)((XmlNode)val).Attributes["value"]).InnerText);
					break;
				case "ulong":
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = ulong.Parse(((XmlNode)((XmlNode)val).Attributes["value"]).InnerText);
					break;
				case "double":
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = double.Parse(((XmlNode)((XmlNode)val).Attributes["value"]).InnerText);
					break;
				case "string":
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = ((XmlNode)((XmlNode)val).Attributes["value"]).InnerText;
					break;
				case "string[]":
				{
					if (!((XmlNode)val).HasChildNodes)
					{
						break;
					}
					string[] array = new string[((XmlNode)val).ChildNodes.Count];
					int num = 0;
					foreach (XmlElement item2 in (XmlNode)val)
					{
						XmlElement val2 = item2;
						array[num] = ((XmlNode)val2).InnerText;
						num++;
					}
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = array;
					break;
				}
				case "byte[]":
				{
					byte[] value = null;
					switch (_currentversion)
					{
					case "0.01":
						value = new byte[((XmlNode)((XmlNode)val).Attributes["value"]).InnerText.Length];
						value = Encoding.Default.GetBytes(((XmlNode)((XmlNode)val).Attributes["value"]).InnerText);
						break;
					case "0.02":
						value = Convert.FromBase64String(((XmlNode)((XmlNode)val).Attributes["value"]).InnerText);
						break;
					}
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = value;
					break;
				}
				case "enum":
					_preferences[((XmlNode)((XmlNode)val).Attributes["key"]).InnerText] = ((XmlNode)((XmlNode)val).Attributes["value"]).InnerText;
					break;
				}
			}
			catch (Exception)
			{
			}
		}
	}

	private XmlElement ToXmlElement(XmlDocument doc)
	{
		//IL_006a: Unknown result type (might be due to invalid IL or missing references)
		//IL_0075: Expected O, but got Unknown
		XmlElement val = doc.CreateElement("properties");
		foreach (object preference in _preferences)
		{
			DictionaryEntry dictionaryEntry = (DictionaryEntry)preference;
			if (dictionaryEntry.Value == null || _runtimePrefs.Contains(dictionaryEntry.Key))
			{
				continue;
			}
			if (dictionaryEntry.Value is XmlElement)
			{
				((XmlNode)val).AppendChild(doc.ImportNode((XmlNode)(XmlElement)dictionaryEntry.Value, true));
				continue;
			}
			string text = "";
			XmlElement val2 = doc.CreateElement("property");
			XmlAttribute val3 = doc.CreateAttribute("key");
			((XmlNode)val3).InnerText = dictionaryEntry.Key.ToString();
			((XmlNode)val2).Attributes.Append(val3);
			if (dictionaryEntry.Value is byte)
			{
				XmlAttribute val4 = doc.CreateAttribute("value");
				((XmlNode)val4).InnerText = dictionaryEntry.Value.ToString();
				((XmlNode)val2).Attributes.Append(val4);
				text = "byte";
			}
			if (dictionaryEntry.Value is int)
			{
				XmlAttribute val5 = doc.CreateAttribute("value");
				((XmlNode)val5).InnerText = dictionaryEntry.Value.ToString();
				((XmlNode)val2).Attributes.Append(val5);
				text = "int";
			}
			if (dictionaryEntry.Value is uint)
			{
				XmlAttribute val6 = doc.CreateAttribute("value");
				((XmlNode)val6).InnerText = dictionaryEntry.Value.ToString();
				((XmlNode)val2).Attributes.Append(val6);
				text = "uint";
			}
			if (dictionaryEntry.Value is bool)
			{
				XmlAttribute val7 = doc.CreateAttribute("value");
				((XmlNode)val7).InnerText = dictionaryEntry.Value.ToString();
				((XmlNode)val2).Attributes.Append(val7);
				text = "bool";
			}
			if (dictionaryEntry.Value is short)
			{
				XmlAttribute val8 = doc.CreateAttribute("value");
				((XmlNode)val8).InnerText = dictionaryEntry.Value.ToString();
				((XmlNode)val2).Attributes.Append(val8);
				text = "short";
			}
			if (dictionaryEntry.Value is ushort)
			{
				XmlAttribute val9 = doc.CreateAttribute("value");
				((XmlNode)val9).InnerText = dictionaryEntry.Value.ToString();
				((XmlNode)val2).Attributes.Append(val9);
				text = "ushort";
			}
			if (dictionaryEntry.Value is float)
			{
				XmlAttribute val10 = doc.CreateAttribute("value");
				((XmlNode)val10).InnerText = dictionaryEntry.Value.ToString();
				((XmlNode)val2).Attributes.Append(val10);
				text = "float";
			}
			if (dictionaryEntry.Value is long)
			{
				XmlAttribute val11 = doc.CreateAttribute("value");
				((XmlNode)val11).InnerText = dictionaryEntry.Value.ToString();
				((XmlNode)val2).Attributes.Append(val11);
				text = "long";
			}
			if (dictionaryEntry.Value is ulong)
			{
				XmlAttribute val12 = doc.CreateAttribute("value");
				((XmlNode)val12).InnerText = dictionaryEntry.Value.ToString();
				((XmlNode)val2).Attributes.Append(val12);
				text = "ulong";
			}
			if (dictionaryEntry.Value is double)
			{
				XmlAttribute val13 = doc.CreateAttribute("value");
				((XmlNode)val13).InnerText = dictionaryEntry.Value.ToString();
				((XmlNode)val2).Attributes.Append(val13);
				text = "double";
			}
			if (dictionaryEntry.Value is string)
			{
				XmlAttribute val14 = doc.CreateAttribute("value");
				((XmlNode)val14).InnerText = dictionaryEntry.Value.ToString();
				((XmlNode)val2).Attributes.Append(val14);
				text = "string";
			}
			if (dictionaryEntry.Value is string[])
			{
				text = "string[]";
				string[] array = (string[])dictionaryEntry.Value;
				foreach (string innerText in array)
				{
					XmlElement val15 = doc.CreateElement("entry");
					((XmlNode)val15).InnerText = innerText;
					((XmlNode)val2).AppendChild((XmlNode)(object)val15);
				}
			}
			if (dictionaryEntry.Value is byte[])
			{
				XmlAttribute val16 = doc.CreateAttribute("value");
				switch (_version)
				{
				case "0.01":
					((XmlNode)val16).InnerText = Encoding.Default.GetString((byte[])dictionaryEntry.Value);
					break;
				case "0.02":
					((XmlNode)val16).InnerText = Convert.ToBase64String((byte[])dictionaryEntry.Value);
					break;
				}
				((XmlNode)val2).Attributes.Append(val16);
				text = "byte[]";
			}
			if (dictionaryEntry.Value is Enum)
			{
				XmlAttribute val17 = doc.CreateAttribute("value");
				((XmlNode)val17).InnerText = dictionaryEntry.Value.ToString();
				((XmlNode)val2).Attributes.Append(val17);
				text = "enum";
			}
			if (text != "")
			{
				XmlAttribute val18 = doc.CreateAttribute("type");
				((XmlNode)val18).InnerText = text;
				((XmlNode)val2).Attributes.Append(val18);
			}
			((XmlNode)val).AppendChild((XmlNode)(object)val2);
		}
		return val;
	}

	public object GetProperty(string key, object defaultvalue)
	{
		if (!_preferences.ContainsKey(key))
		{
			if (defaultvalue != null)
			{
				_preferences[key] = defaultvalue;
			}
			return defaultvalue;
		}
		return _preferences[key];
	}

	public object GetProperty(string key)
	{
		if (!_preferences.ContainsKey(key))
		{
			object value = null;
			PropertyDefaultArgs propertyDefaultArgs = new PropertyDefaultArgs(key, value);
			OnGetDefault(propertyDefaultArgs);
			if (propertyDefaultArgs.Value != null)
			{
				_preferences[key] = propertyDefaultArgs.Value;
				return propertyDefaultArgs.Value;
			}
		}
		return _preferences[key];
	}

	public byte GetByte(string key, byte defaultvalue)
	{
		return (byte)GetProperty(key, defaultvalue);
	}

	public byte GetByte(string key)
	{
		return (byte)GetProperty(key);
	}

	public int GetInt(string key, int defaultvalue)
	{
		return (int)GetProperty(key, defaultvalue);
	}

	public int GetInt(string key)
	{
		return (int)GetProperty(key);
	}

	public uint GetUInt(string key, uint defaultvalue)
	{
		return (uint)(int)GetProperty(key, defaultvalue);
	}

	public uint GetUInt(string key)
	{
		object property = GetProperty(key);
		if ((object)property.GetType() == typeof(uint))
		{
			return (uint)property;
		}
		return (uint)(int)property;
	}

	public bool GetBool(string key, bool defaultvalue)
	{
		return (bool)GetProperty(key, defaultvalue);
	}

	public bool GetBool(string key)
	{
		return (bool)GetProperty(key);
	}

	public short GetShort(string key, short defaultvalue)
	{
		return (short)GetProperty(key, defaultvalue);
	}

	public short GetShort(string key)
	{
		return (short)GetProperty(key);
	}

	public ushort GetUShort(string key, ushort defaultvalue)
	{
		return (ushort)GetProperty(key, defaultvalue);
	}

	public ushort GetUShort(string key)
	{
		return (ushort)GetProperty(key);
	}

	public float GetFloat(string key, float defaultvalue)
	{
		return (float)GetProperty(key, defaultvalue);
	}

	public float GetFloat(string key)
	{
		return (float)GetProperty(key);
	}

	public long GetLong(string key, long defaultvalue)
	{
		return (long)GetProperty(key, defaultvalue);
	}

	public long GetLong(string key)
	{
		return (long)GetProperty(key);
	}

	public ulong GetULong(string key, ulong defaultvalue)
	{
		return (ulong)GetProperty(key, defaultvalue);
	}

	public ulong GetULong(string key)
	{
		return (ulong)GetProperty(key);
	}

	public double GetDouble(string key, double defaultvalue)
	{
		return (double)GetProperty(key, defaultvalue);
	}

	public double GetDouble(string key)
	{
		return (double)GetProperty(key);
	}

	public string GetString(string key, string defaultvalue)
	{
		return GetProperty(key, defaultvalue).ToString();
	}

	public string GetString(string key)
	{
		return GetProperty(key).ToString();
	}

	public byte[] GetByteArray(string key, byte[] defaultvalue)
	{
		return (byte[])GetProperty(key, defaultvalue);
	}

	public byte[] GetByteArray(string key)
	{
		return (byte[])GetProperty(key);
	}

	public string[] GetStringArray(string key, string[] defaultvalue)
	{
		return (string[])GetProperty(key, defaultvalue);
	}

	public string[] GetStringArray(string key)
	{
		return (string[])GetProperty(key);
	}

	public Enum GetEnum(string key, Enum defaultvalue)
	{
		return (Enum)Enum.Parse(defaultvalue.GetType(), GetProperty(key, defaultvalue).ToString());
	}

	public void SetProperty(string key, object val)
	{
		if (val == null)
		{
			return;
		}
		object obj = _preferences[key];
		if (!val.Equals(obj))
		{
			_preferences[key] = val;
			PropertyEventArgs propertyEventArgs = new PropertyEventArgs(key, obj, val);
			OnPropertyChanged(propertyEventArgs);
			if (propertyEventArgs.NewValue != obj)
			{
				_preferences[key] = propertyEventArgs.NewValue;
			}
		}
	}

	public void SetProperty(string key, object val, bool raise)
	{
		object obj = _preferences[key];
		if (val.Equals(obj))
		{
			return;
		}
		_preferences[key] = val;
		if (raise)
		{
			PropertyEventArgs propertyEventArgs = new PropertyEventArgs(key, obj, val);
			OnPropertyChanged(propertyEventArgs);
			if (propertyEventArgs.NewValue != obj)
			{
				_preferences[key] = propertyEventArgs.NewValue;
			}
		}
	}

	public void SetRuntimeProperty(string key, object val)
	{
		_runtimePrefs.Add(key);
		object obj = _preferences[key];
		if (!val.Equals(obj))
		{
			_preferences[key] = val;
			PropertyEventArgs propertyEventArgs = new PropertyEventArgs(key, obj, val);
			OnPropertyChanged(propertyEventArgs);
			if (propertyEventArgs.NewValue != obj)
			{
				_preferences[key] = propertyEventArgs.NewValue;
			}
		}
	}

	public void SetRuntimeProperty(string key, object val, bool raise)
	{
		_runtimePrefs.Add(key);
		object obj = _preferences[key];
		if (val.Equals(obj))
		{
			return;
		}
		_preferences[key] = val;
		if (raise)
		{
			PropertyEventArgs propertyEventArgs = new PropertyEventArgs(key, obj, val);
			OnPropertyChanged(propertyEventArgs);
			if (propertyEventArgs.NewValue != obj)
			{
				_preferences[key] = propertyEventArgs.NewValue;
			}
		}
	}

	protected void OnPropertyChanged(PropertyEventArgs e)
	{
		if (this.PropertyChanged != null)
		{
			this.PropertyChanged(this, e);
		}
	}

	protected void OnGetDefault(PropertyDefaultArgs e)
	{
		if (this.PropertyDefaults != null)
		{
			this.PropertyDefaults(this, e);
		}
	}

	protected void OnPropertyLoaded(PropertyLoadedArgs e)
	{
		if (this.PropertyLoaded != null)
		{
			this.PropertyLoaded(this, e);
		}
	}
}
