using System;
using System.Collections;
using System.Globalization;
using System.IO;
using System.Text.RegularExpressions;
using System.Xml;

namespace eLePhant.Classes;

public class Globalization
{
	private string _path;

	private string _prefix;

	private string _extension;

	private string _sysCulture;

	private string _currentCulture;

	private SortedList _dictionary = new SortedList();

	private SortedList _languageFiles = new SortedList();

	public string this[string key]
	{
		get
		{
			try
			{
				if (key.IndexOf("_") < 0 || key.Length > 40)
				{
					return key;
				}
				string text = (string)_dictionary[key];
				if (text == null && _currentCulture != "en-US")
				{
					string currentCulture = _currentCulture;
					Language = "en-US";
					text = (string)_dictionary[key];
					Language = currentCulture;
				}
				if (text == null)
				{
					text = key;
				}
				return text;
			}
			catch
			{
				return "";
			}
		}
	}

	public string Language
	{
		get
		{
			return _currentCulture;
		}
		set
		{
			_dictionary.Clear();
			LoadLanguage(value);
		}
	}

	public string[] Languages
	{
		get
		{
			string[] array = new string[_languageFiles.Count];
			IList keyList = _languageFiles.GetKeyList();
			for (int i = 0; i < _languageFiles.Count; i++)
			{
				array[i] = keyList[i].ToString();
			}
			return array;
		}
	}

	public Globalization(string path, string prefix, string extension, string sysCulture)
	{
		_path = path;
		_prefix = prefix;
		_extension = extension;
		if (sysCulture == null)
		{
			_sysCulture = CultureInfo.CurrentCulture.Name;
		}
		else
		{
			_sysCulture = sysCulture;
		}
		if (_sysCulture.Length > 2)
		{
			_sysCulture.Split("-".ToCharArray());
		}
		GetLanguageFiles();
		LoadLanguage(_sysCulture);
	}

	private void LoadLanguage(string language)
	{
		//IL_008f: Unknown result type (might be due to invalid IL or missing references)
		//IL_0095: Invalid comparison between Unknown and I4
		//IL_0086: Unknown result type (might be due to invalid IL or missing references)
		//IL_008c: Expected O, but got Unknown
		if (language.Length == 0)
		{
			language = _sysCulture;
		}
		if (!_languageFiles.Contains(language))
		{
			string[] array = null;
			array = _sysCulture.Split("-".ToCharArray());
			string text = array[0] + "-" + array[0].ToUpper();
			language = ((!_languageFiles.Contains(text)) ? "en-US" : text);
		}
		string path = _languageFiles[language].ToString();
		XmlTextReader val = null;
		try
		{
			val = new XmlTextReader(Path.Combine(_path, path));
			while (((XmlReader)val).Read())
			{
				if ((int)((XmlReader)val).NodeType == 1 && ((XmlReader)val).LocalName.Equals("entry") && !_dictionary.Contains(((XmlReader)val)["key"]))
				{
					try
					{
						_dictionary.Add(((XmlReader)val)["key"], ((XmlReader)val).ReadString());
					}
					catch (Exception)
					{
					}
				}
			}
		}
		catch (Exception)
		{
		}
		finally
		{
			if (val != null)
			{
				((XmlReader)val).Close();
			}
			_currentCulture = language;
		}
	}

	private void GetLanguageFiles()
	{
		DirectoryInfo directoryInfo = new DirectoryInfo(_path);
		FileInfo[] files = directoryInfo.GetFiles(_prefix + "*." + _extension);
		foreach (FileSystemInfo fileSystemInfo in files)
		{
			Regex regex = new Regex(_prefix + "(?<lang>.*)\\." + _extension, RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
			string key = regex.Match(fileSystemInfo.Name).Result("${lang}");
			_languageFiles.Add(key, fileSystemInfo.Name);
		}
	}
}
