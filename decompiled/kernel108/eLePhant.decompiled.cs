using System;
using System.Collections;
using System.Collections.Specialized;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Globalization;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Runtime.Remoting;
using System.Runtime.Remoting.Channels;
using System.Runtime.Remoting.Channels.Tcp;
using System.Runtime.Remoting.Messaging;
using System.Runtime.Serialization.Formatters;
using System.Runtime.Serialization.Formatters.Binary;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Web;
using System.Xml;
using ICSharpCode.SharpZipLib;
using ICSharpCode.SharpZipLib.GZip;
using ICSharpCode.SharpZipLib.Zip;
using ICSharpCode.SharpZipLib.Zip.Compression;
using ICSharpCode.SharpZipLib.Zip.Compression.Streams;
using eLePhant.Classes;
using eLePhant.Resources;
using eLePhant.TelnetInterface;
using eLePhant.Types;
using eLePhant.WebInterface;
using eLePhant.eDonkey;

[assembly: AssemblyKeyFile("..\\..\\eLePhant.key")]
[assembly: AssemblyDelaySign(false)]
[assembly: AssemblyTitle("lphant")]
[assembly: AssemblyKeyName("")]
[assembly: AssemblyProduct("lphant")]
[assembly: AssemblyDescription("lphant Kernel")]
[assembly: AssemblyCopyright("Copyright (C)2003 Juanjo < j_u_a_n_j_o@users.sourceforge.net / http://lphant.sourceforge.net >")]
[assembly: AssemblyTrademark("")]
[assembly: AssemblyCompany("www.lphant.com")]
[assembly: AssemblyConfiguration("")]
[assembly: AssemblyVersion("1.0.8.30728")]
namespace eLePhant.Classes
{
	public abstract class RC4 : SymmetricAlgorithm
	{
		private static KeySizes[] s_legalBlockSizes = new KeySizes[1]
		{
			new KeySizes(64, 64, 0)
		};

		private static KeySizes[] s_legalKeySizes = new KeySizes[1]
		{
			new KeySizes(40, 2048, 8)
		};

		public RC4()
		{
			KeySizeValue = 128;
			BlockSizeValue = 64;
			FeedbackSizeValue = BlockSizeValue;
			LegalBlockSizesValue = s_legalBlockSizes;
			LegalKeySizesValue = s_legalKeySizes;
		}

		public new static RC4 Create()
		{
			return Create("RC4");
		}

		public new static RC4 Create(string algName)
		{
			object obj = CryptoConfig.CreateFromName(algName);
			if (obj == null)
			{
				obj = new ARC4Managed();
			}
			return (RC4)obj;
		}
	}
	public class ARC4Managed : RC4, ICryptoTransform, IDisposable
	{
		private byte[] key;

		private byte[] state;

		private byte x;

		private byte y;

		private bool m_disposed;

		protected int ignoreBytes;

		public override byte[] Key
		{
			get
			{
				return (byte[])key.Clone();
			}
			set
			{
				key = (byte[])value.Clone();
				KeySetup(key);
			}
		}

		public bool CanReuseTransform => false;

		public bool CanTransformMultipleBlocks => true;

		public int InputBlockSize => 1;

		public int OutputBlockSize => 1;

		public ARC4Managed()
		{
			state = new byte[256];
			m_disposed = false;
		}

		~ARC4Managed()
		{
			try
			{
				Dispose(disposing: true);
			}
			finally
			{
				((SymmetricAlgorithm)this).Finalize();
			}
		}

		protected override void Dispose(bool disposing)
		{
			if (!m_disposed)
			{
				x = 0;
				y = 0;
				if (key != null)
				{
					Array.Clear(key, 0, key.Length);
					key = null;
				}
				Array.Clear(state, 0, state.Length);
				state = null;
				GC.SuppressFinalize(this);
				m_disposed = true;
			}
		}

		public override ICryptoTransform CreateEncryptor(byte[] rgbKey, byte[] rgvIV)
		{
			Key = rgbKey;
			return this;
		}

		public override ICryptoTransform CreateDecryptor(byte[] rgbKey, byte[] rgvIV)
		{
			Key = rgbKey;
			return CreateEncryptor();
		}

		public override void GenerateIV()
		{
			IV = new byte[0];
		}

		public override void GenerateKey()
		{
		}

		private void KeySetup(byte[] key)
		{
			byte b = 0;
			byte b2 = 0;
			for (int i = 0; i < 256; i++)
			{
				state[i] = (byte)i;
			}
			x = 0;
			y = 0;
			for (int j = 0; j < 256; j++)
			{
				b2 = (byte)(key[b] + state[j] + b2);
				byte b3 = state[j];
				state[j] = state[b2];
				state[b2] = b3;
				b = (byte)((b + 1) % key.Length);
			}
			if (ignoreBytes > 0)
			{
				DiscardBytes();
			}
		}

		private void CheckInput(byte[] inputBuffer, int inputOffset, int inputCount)
		{
			if (inputBuffer == null)
			{
				throw new ArgumentNullException("inputBuffer");
			}
			if (inputOffset < 0)
			{
				throw new ArgumentOutOfRangeException("inputOffset", "< 0");
			}
			if (inputCount < 0)
			{
				throw new ArgumentOutOfRangeException("inputCount", "< 0");
			}
			if (inputOffset > inputBuffer.Length - inputCount)
			{
				throw new ArgumentException("inputBuffer", "Overflow");
			}
		}

		public int TransformBlock(byte[] inputBuffer, int inputOffset, int inputCount, byte[] outputBuffer, int outputOffset)
		{
			CheckInput(inputBuffer, inputOffset, inputCount);
			if (outputBuffer == null)
			{
				throw new ArgumentNullException("outputBuffer");
			}
			if (outputOffset < 0)
			{
				throw new ArgumentOutOfRangeException("outputOffset", "< 0");
			}
			if (outputOffset > outputBuffer.Length - inputCount)
			{
				throw new ArgumentException("outputBuffer", "Overflow");
			}
			return InternalTransformBlock(inputBuffer, inputOffset, inputCount, outputBuffer, outputOffset);
		}

		protected void DiscardBytes()
		{
			for (int i = 0; i < ignoreBytes; i++)
			{
				x++;
				y = (byte)(state[x] + y);
				byte b = state[x];
				state[x] = state[y];
				state[y] = b;
				_ = state[x];
				_ = state[y];
			}
		}

		private int InternalTransformBlock(byte[] inputBuffer, int inputOffset, int inputCount, byte[] outputBuffer, int outputOffset)
		{
			for (int i = 0; i < inputCount; i++)
			{
				x++;
				y = (byte)(state[x] + y);
				byte b = state[x];
				state[x] = state[y];
				state[y] = b;
				byte b2 = (byte)(state[x] + state[y]);
				outputBuffer[outputOffset + i] = (byte)(inputBuffer[inputOffset + i] ^ state[b2]);
			}
			return inputCount;
		}

		public byte[] TransformFinalBlock(byte[] inputBuffer, int inputOffset, int inputCount)
		{
			CheckInput(inputBuffer, inputOffset, inputCount);
			byte[] array = new byte[inputCount];
			InternalTransformBlock(inputBuffer, inputOffset, inputCount, array, 0);
			return array;
		}
	}
	public class MARC4Managed : ARC4Managed
	{
		public MARC4Managed()
		{
			ignoreBytes = 256;
		}

		public void DiscardNBytes(int n)
		{
			ignoreBytes = n;
			DiscardBytes();
		}
	}
	public class CMARC4Decoder
	{
		public SymmetricAlgorithm algorithm;

		public ICryptoTransform decryptor;

		public byte[] LastKey;

		public CMARC4Decoder(byte[] key)
		{
			algorithm = new MARC4Managed();
			algorithm.Key = key;
			decryptor = algorithm.CreateDecryptor();
			LastKey = key;
		}

		public byte[] Decript(byte[] data)
		{
			byte[] array = new byte[data.Length];
			decryptor.TransformBlock(data, 0, data.Length, array, 0);
			return array;
		}

		public byte[] DecriptFinal(byte[] data)
		{
			return decryptor.TransformFinalBlock(data, 0, data.Length);
		}
	}
	public class CMARC4Tool
	{
		private MemoryStream ms = new MemoryStream();

		private MARC4Managed arc4algo = new MARC4Managed();

		public static byte[] Decrypt(byte[] cipherData, byte[] key)
		{
			MemoryStream memoryStream = new MemoryStream();
			MARC4Managed mARC4Managed = new MARC4Managed();
			mARC4Managed.KeySize = key.Length * 8;
			mARC4Managed.Key = key;
			CryptoStream cryptoStream = new CryptoStream(memoryStream, mARC4Managed.CreateDecryptor(), CryptoStreamMode.Write);
			cryptoStream.Write(cipherData, 0, cipherData.Length);
			cryptoStream.Close();
			return memoryStream.ToArray();
		}

		public static byte[] Decrypt(byte[] cipherData, byte[] key, int discardBytes)
		{
			MemoryStream memoryStream = new MemoryStream();
			MARC4Managed mARC4Managed = new MARC4Managed();
			mARC4Managed.KeySize = key.Length * 8;
			mARC4Managed.Key = key;
			mARC4Managed.DiscardNBytes(discardBytes);
			CryptoStream cryptoStream = new CryptoStream(memoryStream, mARC4Managed.CreateDecryptor(), CryptoStreamMode.Write);
			cryptoStream.Write(cipherData, 0, cipherData.Length);
			cryptoStream.Close();
			return memoryStream.ToArray();
		}

		public static byte[] Encrypt(byte[] clearData, byte[] key)
		{
			MemoryStream memoryStream = new MemoryStream();
			MARC4Managed mARC4Managed = new MARC4Managed();
			mARC4Managed.KeySize = key.Length * 8;
			mARC4Managed.Key = key;
			CryptoStream cryptoStream = new CryptoStream(memoryStream, mARC4Managed.CreateEncryptor(), CryptoStreamMode.Write);
			cryptoStream.Write(clearData, 0, clearData.Length);
			cryptoStream.Close();
			return memoryStream.ToArray();
		}
	}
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
				PropertyEventArgs e = new PropertyEventArgs(key, obj, val);
				OnPropertyChanged(e);
				if (e.NewValue != obj)
				{
					_preferences[key] = e.NewValue;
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
				PropertyEventArgs e = new PropertyEventArgs(key, obj, val);
				OnPropertyChanged(e);
				if (e.NewValue != obj)
				{
					_preferences[key] = e.NewValue;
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
				PropertyEventArgs e = new PropertyEventArgs(key, obj, val);
				OnPropertyChanged(e);
				if (e.NewValue != obj)
				{
					_preferences[key] = e.NewValue;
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
				PropertyEventArgs e = new PropertyEventArgs(key, obj, val);
				OnPropertyChanged(e);
				if (e.NewValue != obj)
				{
					_preferences[key] = e.NewValue;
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
	public class PropertyLoadedArgs : EventArgs
	{
		private string _version;

		public string Version => _version;

		public PropertyLoadedArgs(string version)
		{
			_version = version;
		}
	}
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
	internal class HexConvert
	{
		private class ArrayManager
		{
			private class Buffer
			{
				public char[] _charBuffer;

				public int _offset;

				public int _size;

				public Buffer(char[] buffer, int offset, int size)
				{
					_charBuffer = buffer;
					_offset = offset;
					_size = size;
				}
			}

			private Queue _BufferQueue;

			private int _offset;

			private Buffer _CurrentBuffer;

			private Queue BufferQueue
			{
				get
				{
					if (_BufferQueue == null)
					{
						_BufferQueue = new Queue();
					}
					return _BufferQueue;
				}
				set
				{
					_BufferQueue = value;
				}
			}

			private int Offset
			{
				get
				{
					return _offset;
				}
				set
				{
					_offset = value;
				}
			}

			internal char[] CurrentBuffer
			{
				get
				{
					if (_CurrentBuffer != null)
					{
						return _CurrentBuffer._charBuffer;
					}
					return null;
				}
			}

			internal int CurrentBufferOffset
			{
				get
				{
					if (_CurrentBuffer != null)
					{
						return _CurrentBuffer._offset;
					}
					return 0;
				}
			}

			internal int CurrentBufferLength
			{
				get
				{
					if (_CurrentBuffer != null)
					{
						return _CurrentBuffer._size;
					}
					return 0;
				}
			}

			internal int Length
			{
				get
				{
					int num = 0;
					if (_CurrentBuffer != null)
					{
						num += _CurrentBuffer._size - _CurrentBuffer._offset;
					}
					IEnumerator enumerator = BufferQueue.GetEnumerator();
					while (enumerator.MoveNext())
					{
						Buffer buffer = (Buffer)enumerator.Current;
						num += buffer._size - buffer._offset;
					}
					return num;
				}
			}

			internal char this[int index]
			{
				get
				{
					char result = '\0';
					if (_CurrentBuffer == null)
					{
						if (BufferQueue.Count <= 0)
						{
							return result;
						}
						_CurrentBuffer = (Buffer)BufferQueue.Dequeue();
					}
					if (_CurrentBuffer._offset + index - Offset >= _CurrentBuffer._size)
					{
						Offset = index;
						_CurrentBuffer = ((BufferQueue.Count > 0) ? ((Buffer)BufferQueue.Dequeue()) : null);
					}
					if (_CurrentBuffer != null)
					{
						result = _CurrentBuffer._charBuffer[_CurrentBuffer._offset + (index - Offset)];
					}
					return result;
				}
			}

			internal void Append(char[] buffer, int offset, int size)
			{
				BufferQueue.Enqueue(new Buffer(buffer, offset, size));
			}

			internal void CleanUp(int internalBufferOffset)
			{
				if (_CurrentBuffer != null)
				{
					_CurrentBuffer._offset += internalBufferOffset - Offset;
					Offset = 0;
				}
			}

			internal void Refresh()
			{
				BufferQueue = new Queue();
				_CurrentBuffer = null;
				_offset = 0;
			}

			internal ArrayManager()
			{
				BufferQueue = null;
				_offset = 0;
				_CurrentBuffer = null;
			}
		}

		private class BinHexEncoder
		{
			private const string s_hexDigits = "0123456789ABCDEF";

			internal static string EncodeToBinHex(byte value)
			{
				return new string(new char[2]
				{
					"0123456789ABCDEF"[value >> 4],
					"0123456789ABCDEF"[value & 0xF]
				}, 0, 2);
			}

			internal static string EncodeToBinHex(byte[] inArray, int offsetIn, int count)
			{
				if (inArray == null)
				{
					throw new ArgumentNullException("inArray");
				}
				if (0 > offsetIn)
				{
					throw new ArgumentOutOfRangeException("offsetIn");
				}
				if (0 > count)
				{
					throw new ArgumentOutOfRangeException("count");
				}
				if (count > inArray.Length - offsetIn)
				{
					throw new ArgumentException("count > inArray.Length - offsetIn");
				}
				char[] array = new char[2 * count];
				int length = EncodeToBinHex(inArray, offsetIn, count, array);
				return new string(array, 0, length);
			}

			private static int EncodeToBinHex(byte[] inArray, int offsetIn, int count, char[] outArray)
			{
				int num = 0;
				int num2 = 0;
				int num3 = outArray.Length;
				for (int i = 0; i < count; i++)
				{
					byte b = inArray[offsetIn++];
					outArray[num++] = "0123456789ABCDEF"[b >> 4];
					if (num == num3)
					{
						break;
					}
					outArray[num++] = "0123456789ABCDEF"[b & 0xF];
					if (num == num3)
					{
						break;
					}
				}
				return num - num2;
			}
		}

		private class BinHexDecoder
		{
			private ArrayManager _charBuffer = new ArrayManager();

			private bool _HighNibblePresent = false;

			private byte _highHalfByte = 0;

			internal int BitsFilled
			{
				get
				{
					if (!_HighNibblePresent)
					{
						return 0;
					}
					return 4;
				}
			}

			internal byte[] DecodeBinHex(char[] inArray, int offset, bool flush)
			{
				int num = inArray.Length;
				byte[] array = new byte[(num - offset + 1) / 2];
				int num2 = DecodeBinHex(inArray, offset, inArray.Length, array, 0, array.Length, flush);
				if (num2 != array.Length)
				{
					byte[] array2 = new byte[num2];
					Array.Copy(array, array2, num2);
					array = array2;
				}
				return array;
			}

			internal int DecodeBinHex(char[] inArray, int offset, int inLength, byte[] outArray, int offsetOut, int countOut, bool flush)
			{
				if (0 > offset)
				{
					throw new ArgumentOutOfRangeException("offset");
				}
				if (0 > offsetOut)
				{
					throw new ArgumentOutOfRangeException("offsetOut");
				}
				int num = ((inArray != null) ? inArray.Length : 0);
				if (num < inLength)
				{
					throw new ArgumentOutOfRangeException("inLength");
				}
				int num2 = outArray.Length;
				if (num2 < countOut + offsetOut)
				{
					throw new ArgumentOutOfRangeException("offsetOut");
				}
				int num3 = inLength - offset;
				if (flush)
				{
					_charBuffer.Refresh();
				}
				if (num3 > 0)
				{
					_charBuffer.Append(inArray, offset, inLength);
				}
				if (_charBuffer.Length == 0 || countOut == 0)
				{
					return 0;
				}
				countOut += offsetOut;
				byte b = 0;
				int length = _charBuffer.Length;
				int num4 = offsetOut;
				int num5 = 0;
				do
				{
					char c = _charBuffer[num5++];
					if (c >= 'a' && c <= 'f')
					{
						b = (byte)(10 + c - 97);
					}
					else if (c >= 'A' && c <= 'F')
					{
						b = (byte)(10 + c - 65);
					}
					else if (c >= '0' && c <= '9')
					{
						b = (byte)(c - 48);
					}
					else if (char.IsWhiteSpace(c))
					{
						continue;
					}
					if (_HighNibblePresent)
					{
						outArray[num4++] = (byte)((_highHalfByte << 4) + b);
						_HighNibblePresent = false;
						if (num4 == countOut)
						{
							break;
						}
					}
					else
					{
						_highHalfByte = b;
						_HighNibblePresent = true;
					}
				}
				while (num5 < length);
				_charBuffer.CleanUp(num5);
				return num4 - offsetOut;
			}

			internal void Flush()
			{
				if (_charBuffer != null)
				{
					_charBuffer.Refresh();
				}
				_HighNibblePresent = false;
			}
		}

		public static string ToBinHex(byte[] inArray)
		{
			return BinHexEncoder.EncodeToBinHex(inArray, 0, inArray.Length);
		}

		public static string ToBinHex(byte value)
		{
			return BinHexEncoder.EncodeToBinHex(value);
		}

		public static byte[] FromBinHex(string inArray)
		{
			BinHexDecoder binHexDecoder = new BinHexDecoder();
			return binHexDecoder.DecodeBinHex(inArray.ToCharArray(), 0, flush: true);
		}
	}
}
namespace eLePhant.eDonkey
{
	public class CCategory
	{
		private string m_Name;

		private uint m_Color;

		private uint m_ID;

		private string m_AutoString;

		private string m_Folder;

		public string Name
		{
			get
			{
				return m_Name;
			}
			set
			{
				m_Name = value;
			}
		}

		public string AutoString
		{
			get
			{
				return m_AutoString;
			}
			set
			{
				m_AutoString = value;
			}
		}

		public uint Color
		{
			get
			{
				return m_Color;
			}
			set
			{
				m_Color = value;
			}
		}

		public uint ID
		{
			get
			{
				return m_ID;
			}
			set
			{
				m_ID = value;
			}
		}

		public string Folder
		{
			get
			{
				return m_Folder;
			}
			set
			{
				m_Folder = value;
			}
		}
	}
	internal class CCategoriesList
	{
		public ArrayList List;

		private string m_xmlRootNode;

		private string m_version;

		private string m_currentversion;

		private string m_configDirectory;

		private string m_fileName;

		public string this[uint ID]
		{
			get
			{
				for (int i = 0; i < List.Count; i++)
				{
					CCategory cCategory = (CCategory)List[i];
					if (cCategory.ID == ID)
					{
						return cCategory.Name;
					}
				}
				return "";
			}
		}

		public CCategoriesList()
		{
			m_xmlRootNode = "lphantCategoriest";
			m_version = "0.1";
			m_configDirectory = CKernel.DllDirectory;
			m_fileName = "categories.xml";
			List = new ArrayList();
			m_Load();
		}

		private void m_Load()
		{
			//IL_0000: Unknown result type (might be due to invalid IL or missing references)
			//IL_0006: Expected O, but got Unknown
			try
			{
				XmlDocument val = new XmlDocument();
				val.Load(Path.Combine(m_configDirectory, m_fileName));
				m_currentversion = ((XmlNode)((XmlNode)val.DocumentElement).Attributes["version"]).InnerText;
				m_SetValueFromXmlElement(((XmlNode)val.DocumentElement)["Categories"]);
			}
			catch
			{
			}
		}

		private void m_SetValueFromXmlElement(XmlElement element)
		{
			//IL_0019: Unknown result type (might be due to invalid IL or missing references)
			//IL_001f: Expected O, but got Unknown
			try
			{
				XmlNodeList childNodes = ((XmlNode)element).ChildNodes;
				foreach (XmlElement item in childNodes)
				{
					XmlElement val = item;
					if (!(((XmlNode)val).Name == "Category"))
					{
						continue;
					}
					CCategory cCategory = new CCategory();
					cCategory.Name = ((XmlNode)((XmlNode)val).Attributes["Name"]).InnerText;
					cCategory.AutoString = ((XmlNode)((XmlNode)val).Attributes["AutoString"]).InnerText;
					cCategory.Color = uint.Parse(((XmlNode)((XmlNode)val).Attributes["Color"]).InnerText);
					cCategory.ID = uint.Parse(((XmlNode)((XmlNode)val).Attributes["ID"]).InnerText);
					if (val.HasAttribute("Folder"))
					{
						cCategory.Folder = ((XmlNode)((XmlNode)val).Attributes["Folder"]).InnerText;
						if (!Directory.Exists(cCategory.Folder))
						{
							cCategory.Folder = null;
						}
					}
					List.Add(cCategory);
				}
			}
			catch
			{
				CLog.Log(Constants.Log.Info, "Error loading categories list");
			}
		}

		public bool Save()
		{
			//IL_0008: Unknown result type (might be due to invalid IL or missing references)
			//IL_000e: Expected O, but got Unknown
			lock (this)
			{
				try
				{
					XmlDocument val = new XmlDocument();
					val.LoadXml("<?xml version=\"1.0\"?>\n<" + m_xmlRootNode + " version = \"" + m_version + "\" />");
					((XmlNode)val.DocumentElement).AppendChild((XmlNode)(object)m_ToXmlElement(val));
					val.Save(Path.Combine(m_configDirectory, m_fileName));
				}
				catch
				{
					return false;
				}
				return true;
			}
		}

		private XmlElement m_ToXmlElement(XmlDocument doc)
		{
			XmlElement val = doc.CreateElement("Categories");
			foreach (CCategory item in List)
			{
				XmlElement val2 = doc.CreateElement("Category");
				XmlAttribute val3 = doc.CreateAttribute("Name");
				((XmlNode)val3).InnerText = item.Name;
				((XmlNode)val2).Attributes.Append(val3);
				val3 = doc.CreateAttribute("AutoString");
				((XmlNode)val3).InnerText = item.AutoString;
				((XmlNode)val2).Attributes.Append(val3);
				val3 = doc.CreateAttribute("Color");
				((XmlNode)val3).InnerText = item.Color.ToString();
				((XmlNode)val2).Attributes.Append(val3);
				val3 = doc.CreateAttribute("ID");
				((XmlNode)val3).InnerText = item.ID.ToString();
				((XmlNode)val2).Attributes.Append(val3);
				if (item.Folder != null && item.Folder.Length > 0 && Directory.Exists(item.Folder))
				{
					val3 = doc.CreateAttribute("Folder");
					((XmlNode)val3).InnerText = item.Folder;
					((XmlNode)val2).Attributes.Append(val3);
				}
				((XmlNode)val).AppendChild((XmlNode)(object)val2);
			}
			return val;
		}

		public bool AddorUpdateCategory(uint ID, string name, string auto, uint color, string folder)
		{
			uint num = ID;
			CCategory cCategory = null;
			if (num != 0)
			{
				foreach (CCategory item in List)
				{
					if (item.ID == num)
					{
						cCategory = item;
					}
				}
			}
			else
			{
				uint num2 = 1u;
				foreach (CCategory item2 in List)
				{
					if (item2.ID >= num2)
					{
						num2 = item2.ID + 1;
					}
				}
				num = num2;
			}
			if (cCategory == null)
			{
				cCategory = new CCategory();
				List.Add(cCategory);
			}
			cCategory.ID = num;
			cCategory.Name = name;
			cCategory.Color = color;
			cCategory.AutoString = auto;
			if (Directory.Exists(folder) || folder.Length == 0)
			{
				cCategory.Folder = folder;
			}
			Save();
			return true;
		}

		public bool RemoveCategory(uint ID)
		{
			foreach (CCategory item in List)
			{
				if (item.ID == ID)
				{
					List.Remove(item);
					Save();
					return true;
				}
			}
			return false;
		}

		public CCategory GetCategoryByName(string name)
		{
			foreach (CCategory item in List)
			{
				if (item.Name == name)
				{
					return item;
				}
			}
			return null;
		}

		public CCategory GetCategoryByID(uint id)
		{
			foreach (CCategory item in List)
			{
				if (item.ID == id)
				{
					return item;
				}
			}
			return null;
		}

		public uint GetAutoCategory(string fileName)
		{
			foreach (CCategory item in List)
			{
				if (item.AutoString.Length <= 0)
				{
					continue;
				}
				string[] array = item.AutoString.Split(new char[1] { ' ' });
				string[] array2 = array;
				foreach (string text in array2)
				{
					if (fileName.ToLower().IndexOf(text.ToLower()) >= 0)
					{
						return item.ID;
					}
				}
			}
			return 0u;
		}
	}
	internal class CClient
	{
		public byte[] DownFileHash;

		public CConnection connection;

		private bool m_EmuleProtocol;

		protected uint m_Software;

		private string m_ModVersion;

		private byte m_SourceExchangeVersion;

		private byte m_VersionUDP;

		private byte m_VersionComments;

		private byte m_VersionCompression;

		private byte m_VersionExtendedRequest;

		private bool m_AllowViewSharedFiles;

		private bool m_supportsHorde;

		private bool m_SupportsMultipacket;

		private bool m_SupportsWebCache;

		private bool m_SupportsWebCacheUDP;

		private bool m_WebCacheInfoNeeded;

		private string m_WebCacheName;

		private byte[] m_LocalMasterKey;

		private byte[] m_RemoteMasterKey;

		private byte[] m_LocalSlaveKey;

		private byte[] m_RemoteSlaveKey;

		private uint m_WebCacheUploadId;

		private uint m_WebCacheDownloadId;

		private CWebCacheServerConnection m_WebCacheServerConnection;

		protected CWebCacheClientConnection m_WebCacheClientConnection;

		private CMARC4Decoder m_ARC4Decoder;

		protected CMARC4Decoder m_ARC4Encoder;

		private int m_WebCacheDowloadedBlocks;

		private int m_WebCacheDownErrors;

		private bool m_CachedBlocksSent;

		private byte[] m_UpFileHash;

		private DateTime m_LastUploadRequest;

		private DateTime m_QueueInTime;

		private uint m_ID;

		private string m_strIP;

		private uint m_ServerIP;

		private ushort m_ServerPort;

		private ushort m_UDPPort;

		private byte[] m_UserHash;

		private uint m_UploadRequests;

		private uint m_VersionMajor;

		private uint m_VersionMinor;

		private uint m_VersionRevision;

		private ushort m_Port;

		protected string m_UserName;

		private uint m_QRDownload;

		private uint m_QRDonwloadPrev;

		private uint m_UploadedBytes;

		private uint m_UploadedBytesAcumul;

		protected uint m_DownloadedBytes;

		private uint m_DownloadedBytesAcumul;

		private byte m_ConexionTries;

		private int m_DownloadTries;

		protected Protocol.DownloadState m_DownloadState;

		private Protocol.UploadState m_UploadState;

		private float m_DownloadSpeed;

		private ArrayList m_DownloadSpeeds;

		private float m_UploadSpeed;

		private ArrayList m_UploadSpeeds;

		private DateTime m_TimeStampDownload;

		private uint m_DownloadBytesLastSecond;

		private ArrayList m_UploadBlocks;

		protected ArrayList m_DownloadBlocks;

		private ArrayList m_UploadDataPackets;

		private string m_ClientFileName;

		private CElement m_UploadElement;

		protected CElement m_DownloadElement;

		private DateTime m_StartUploadTransferTime;

		private DateTime m_LastDownloadRequest;

		private DateTime m_LastSourcesRequest;

		private DateTime m_CallBackTime;

		private byte[] m_DownFileChunks;

		private byte[] m_UpFileChunks;

		private int m_LastChunkRequested;

		private string m_Comment;

		private byte m_Rating;

		private int m_BytesSentAcumul;

		private int m_LastSentBytes;

		private int m_AverageBytesSum;

		private bool m_SentComment;

		private StringCollection m_OtherDownFiles;

		private bool m_AskingUDP;

		private bool m_SharedFilesRequested;

		private StringCollection m_ChatMessages;

		private bool m_FirstMessage;

		private bool m_IsSpammer;

		private Constants.FriendLevel m_FriendLevel;

		private bool m_IsPartner;

		private bool m_SupportsPartner;

		private DateTime m_BadPartnerTime;

		private DateTime m_PartnerStartedTime;

		private int m_TimesPartnerSlow;

		private CFileBlock m_SendingBlock;

		public int DownloadingChunk
		{
			get
			{
				if (m_DownloadBlocks != null && m_DownloadBlocks.Count > 0)
				{
					return (int)CHash.GetChunkNumberAt(((CFileBlock)m_DownloadBlocks[0]).start);
				}
				return -1;
			}
		}

		public CWebCacheServerConnection WebCacheServerConnection => m_WebCacheServerConnection;

		public bool IsUploadingToWebCache
		{
			get
			{
				if (m_WebCacheServerConnection != null)
				{
					return m_UploadState == Protocol.UploadState.Uploading;
				}
				return false;
			}
		}

		public bool IsDownloadingFromWebCache
		{
			get
			{
				if (m_WebCacheClientConnection != null)
				{
					return m_DownloadState == Protocol.DownloadState.Downloading;
				}
				return false;
			}
		}

		public uint WebCacheDownloadId => m_WebCacheDownloadId;

		public uint WebCacheUploadId => m_WebCacheUploadId;

		public byte[] RemoteMasterKey => m_RemoteMasterKey;

		public int DownloadTries => m_DownloadTries;

		public uint Version => m_VersionMajor * 100 + m_VersionMinor;

		public ushort Port => m_Port;

		public string UserName => m_UserName;

		public string Software => CKernel.GetSoftwarebyID(m_Software);

		public string ModVersion => m_ModVersion;

		public uint SoftwareID => m_Software;

		public bool EmuleProtocol => m_EmuleProtocol;

		public ushort UDPPort => m_UDPPort;

		public string Comment => m_Comment;

		public byte Rating => m_Rating;

		public bool AskingUDP => m_AskingUDP;

		public bool DownloadVariousFiles
		{
			get
			{
				if (m_OtherDownFiles != null)
				{
					return m_OtherDownFiles.Count > 0;
				}
				return false;
			}
		}

		public DateTime LastUploadRequest
		{
			get
			{
				return m_LastUploadRequest;
			}
			set
			{
				if (DateTime.Now - value < new TimeSpan(0, 15, 0))
				{
					m_LastUploadRequest = DateTime.Now;
				}
				else
				{
					m_LastUploadRequest = value;
				}
			}
		}

		public DateTime QueueInTime
		{
			get
			{
				return m_QueueInTime;
			}
			set
			{
				m_QueueInTime = value;
			}
		}

		public uint UserID => m_ID;

		public uint ServerIP => m_ServerIP;

		public ushort ServerPort => m_ServerPort;

		public byte[] UserHash => m_UserHash;

		public DateTime LastDownloadRequest
		{
			get
			{
				return m_LastDownloadRequest;
			}
			set
			{
				m_LastDownloadRequest = value;
			}
		}

		public uint UploadRequests => m_UploadRequests;

		public uint UploadedBytes => m_UploadedBytes + m_UploadedBytesAcumul;

		public uint DownloadedBytes => m_DownloadedBytes + m_DownloadedBytesAcumul;

		public string ClientFileName => m_ClientFileName;

		public byte[] DownFileChunks
		{
			get
			{
				return m_DownFileChunks;
			}
			set
			{
				m_DownFileChunks = value;
			}
		}

		public byte[] UpFileChunks => m_UpFileChunks;

		public CElement UploadElement => m_UploadElement;

		public CElement DownloadElement
		{
			get
			{
				return m_DownloadElement;
			}
			set
			{
				if (value == null)
				{
					m_DownloadElement = value;
				}
			}
		}

		public uint QRDownload => m_QRDownload;

		public uint QRDownloadPrev => m_QRDonwloadPrev;

		public bool CallBackTimedOut
		{
			get
			{
				if (m_DownloadState == Protocol.DownloadState.WaitCallBack || m_UploadState == Protocol.UploadState.WaitCallBack)
				{
					return DateTime.Now - m_CallBackTime > new TimeSpan(0, 0, 35);
				}
				return false;
			}
		}

		public Protocol.DownloadState DownloadState => m_DownloadState;

		public Protocol.UploadState UploadState
		{
			get
			{
				return m_UploadState;
			}
			set
			{
				m_UploadState = value;
			}
		}

		public float DownloadSpeed => (float)Math.Round(m_DownloadSpeed, 1);

		public float UploadSpeed => (float)Math.Round(m_UploadSpeed / 1024f, 1);

		public bool IsFriend => (int)m_FriendLevel > 0;

		public bool HasFriendSlot => (int)m_FriendLevel > 1;

		public Constants.FriendLevel FriendStatus
		{
			get
			{
				return m_FriendLevel;
			}
			set
			{
				m_FriendLevel = value;
			}
		}

		public byte[] UpFileHash => m_UpFileHash;

		public byte VersionUDP => m_VersionUDP;

		public bool IsPartner
		{
			get
			{
				return m_IsPartner;
			}
			set
			{
				m_IsPartner = value;
			}
		}

		public byte[] LocalMasterKey => m_LocalMasterKey;

		public string WebCacheName => m_WebCacheName;

		public bool SupportsWebCache => m_SupportsWebCache;

		public CClient(CConnection in_connection)
		{
			connection = in_connection;
			m_UploadBlocks = new ArrayList();
			m_UploadDataPackets = new ArrayList();
			m_DownloadBlocks = new ArrayList();
			m_DownloadState = Protocol.DownloadState.None;
			m_UploadState = Protocol.UploadState.None;
			m_UploadElement = null;
			m_LastSourcesRequest = DateTime.MinValue;
			m_DownloadTries = 0;
			m_ClientFileName = "";
			m_Software = 55u;
			m_ModVersion = "";
			m_DownloadSpeeds = new ArrayList();
			m_UploadSpeeds = new ArrayList();
			m_SentComment = false;
			m_LastChunkRequested = -1;
			m_AskingUDP = true;
			m_SharedFilesRequested = false;
			m_CallBackTime = DateTime.MinValue;
			m_FriendLevel = Constants.FriendLevel.NoFriend;
			m_FirstMessage = true;
			m_IsSpammer = false;
			m_IsPartner = false;
			m_SupportsPartner = false;
			m_BadPartnerTime = DateTime.MinValue;
			m_PartnerStartedTime = DateTime.MinValue;
			m_supportsHorde = false;
			m_TimesPartnerSlow = 0;
			m_SupportsWebCache = false;
			m_SupportsWebCacheUDP = false;
			m_WebCacheInfoNeeded = true;
			m_WebCacheName = "";
			m_RemoteMasterKey = new byte[16];
			Random random = new Random((int)(DateTime.Now.Millisecond + in_connection.IP));
			random.NextBytes(m_RemoteMasterKey);
			m_WebCacheUploadId = 0u;
			m_WebCacheDownloadId = 0u;
			m_WebCacheDowloadedBlocks = 0;
			m_WebCacheDownErrors = 0;
			m_CachedBlocksSent = false;
			m_SendingBlock = null;
		}

		public CClient(ushort in_Port, uint in_IP, uint in_ServerIP, ushort in_ServerPort, byte[] in_DownFileHash)
		{
			InitializeClient(in_Port, in_IP, in_ServerIP, in_ServerPort, in_DownFileHash);
		}

		public CClient(ushort in_Port, string in_strIP, uint in_ServerIP, ushort in_ServerPort, byte[] in_DownFileHash)
		{
			IPAddress iPAddress = IPAddress.Parse(in_strIP);
			m_ID = BitConverter.ToUInt32(iPAddress.GetAddressBytes(), 0);
			InitializeClient(in_Port, m_ID, in_ServerIP, in_ServerPort, in_DownFileHash);
		}

		~CClient()
		{
			if (connection != null)
			{
				connection.CloseConnection();
				connection = null;
			}
		}

		private void InitializeClient(ushort in_Port, uint in_IP, uint in_ServerIP, ushort in_ServerPort, byte[] in_DownFileHash)
		{
			m_Port = in_Port;
			m_strIP = in_IP.ToString();
			m_ID = in_IP;
			m_ServerIP = in_ServerIP;
			m_ServerPort = in_ServerPort;
			m_ClientFileName = "";
			m_LastDownloadRequest = DateTime.MinValue;
			m_LastSourcesRequest = DateTime.MinValue;
			m_SourceExchangeVersion = 1;
			m_DownloadTries = 0;
			m_Software = 55u;
			m_ModVersion = "";
			if (in_DownFileHash != null)
			{
				DownFileHash = in_DownFileHash;
			}
			else
			{
				DownFileHash = null;
			}
			m_DownloadState = Protocol.DownloadState.None;
			m_UploadState = Protocol.UploadState.None;
			m_UploadBlocks = new ArrayList();
			m_UploadDataPackets = new ArrayList();
			m_DownloadBlocks = new ArrayList();
			m_UploadElement = null;
			m_ConexionTries = 0;
			m_UserName = "????";
			m_DownloadSpeeds = new ArrayList();
			m_UploadSpeeds = new ArrayList();
			m_LastChunkRequested = -1;
			m_SentComment = false;
			m_AskingUDP = true;
			m_SharedFilesRequested = false;
			m_CallBackTime = DateTime.MinValue;
			m_FriendLevel = Constants.FriendLevel.NoFriend;
			m_FirstMessage = true;
			m_IsSpammer = false;
			m_IsPartner = false;
			m_SupportsPartner = false;
			m_BadPartnerTime = DateTime.MinValue;
			m_PartnerStartedTime = DateTime.MinValue;
			m_supportsHorde = false;
			m_TimesPartnerSlow = 0;
			m_SupportsWebCache = false;
			m_SupportsWebCacheUDP = false;
			m_WebCacheInfoNeeded = true;
			m_WebCacheName = "";
			m_RemoteMasterKey = new byte[16];
			Random random = new Random((int)(DateTime.Now.Millisecond + in_IP));
			random.NextBytes(m_RemoteMasterKey);
			m_WebCacheUploadId = 0u;
			m_WebCacheDownloadId = 0u;
			m_WebCacheDowloadedBlocks = 0;
			m_WebCacheDownErrors = 0;
			m_CachedBlocksSent = false;
			m_SendingBlock = null;
		}

		public void ResetSentComment()
		{
			m_SentComment = false;
		}

		public uint IncUploadRequests()
		{
			return ++m_UploadRequests;
		}

		public void TryDownload()
		{
			DateTime lastDownloadRequest = m_LastDownloadRequest;
			m_LastDownloadRequest = DateTime.Now;
			m_AskingUDP = false;
			if (connection != null && connection.Connected)
			{
				if (m_DownloadState != Protocol.DownloadState.Downloading)
				{
					m_DownloadState = Protocol.DownloadState.Connected;
					m_SendRequestFile();
				}
			}
			else if (CKernel.ConnectionsList.Count() > CKernel.Preferences.GetInt("MaxConnections"))
			{
				m_LastDownloadRequest = lastDownloadRequest + new TimeSpan(0, 0, 30);
			}
			else if (m_ID < 16777216)
			{
				if (CKernel.Preferences.GetUInt("ID") > 16777216)
				{
					m_LastDownloadRequest = DateTime.Now;
					m_UserName += "(LowID)";
					m_DownloadState = Protocol.DownloadState.Connecting;
					Connect();
				}
				else
				{
					m_UserName = "LowIDtoLowID";
				}
			}
			else
			{
				m_DownloadState = Protocol.DownloadState.Connecting;
				Connect();
			}
		}

		public void TryUDPDownload()
		{
			m_AskingUDP = true;
			if (m_EmuleProtocol && m_VersionUDP >= 1 && m_ID > 16777216 && m_UDPPort > 0 && DownFileHash != null && (m_QRDownload > 50 || m_QRDownload == 0) && (!m_SupportsPartner || !CKernel.Queue.AllowNewParner()) && !m_AllowSourceExchangeRequest())
			{
				MemoryStream memoryStream = new MemoryStream();
				if (m_DownloadElement == null)
				{
					m_DownloadElement = CKernel.FilesList[DownFileHash];
				}
				if (m_DownloadElement != null)
				{
					new CFileReaskUDP(memoryStream, DownFileHash, m_VersionUDP, m_DownloadElement.File.ChunksStatus);
					IPEndPoint remoteHost = new IPEndPoint(m_ID, m_UDPPort);
					CKernel.UDPListener.SendPacketUDP(memoryStream.GetBuffer(), remoteHost);
				}
			}
		}

		public bool ProcessHello(bool response, byte[] packet)
		{
			CReceiveHello cReceiveHello = new CReceiveHello(response, new MemoryStream(packet));
			packet = null;
			m_UserHash = cReceiveHello.Hash;
			if (m_Software == 55)
			{
				m_Software = cReceiveHello.software;
				m_VersionMinor = cReceiveHello.Version;
			}
			if (cReceiveHello.ModVersion.Length > 0)
			{
				m_ModVersion = cReceiveHello.ModVersion;
			}
			if (cReceiveHello.software == 0)
			{
				m_EmuleProtocol = true;
			}
			if (cReceiveHello.UserID == 0 || cReceiveHello.UserID > 16777216)
			{
				if (connection != null)
				{
					m_ID = connection.IP;
				}
				else
				{
					m_ID = cReceiveHello.UserID;
				}
			}
			else
			{
				m_ID = cReceiveHello.UserID;
			}
			if (m_ID != 0)
			{
				_ = m_ID;
				_ = cReceiveHello.UserID;
			}
			m_Port = cReceiveHello.UserPort;
			m_UserName = cReceiveHello.UserName;
			m_supportsHorde = cReceiveHello.SupportsHorde;
			if (cReceiveHello.ExtendedInfoComplete)
			{
				m_Software = cReceiveHello.IDClientCompatible;
				m_UDPPort = cReceiveHello.PortUDP;
				m_SourceExchangeVersion = cReceiveHello.VersionSourceExchange;
				m_VersionMinor = cReceiveHello.VersioneMuleMinor;
				m_VersionMajor = cReceiveHello.VersioneMuleMajor;
				m_VersionRevision = cReceiveHello.VersioneMuleRevision;
				m_EmuleProtocol = true;
				m_VersionUDP = cReceiveHello.VersionUDP;
				m_VersionComments = cReceiveHello.VersionComments;
				m_VersionCompression = cReceiveHello.VersionCompression;
				m_VersionExtendedRequest = cReceiveHello.VersionExtendedRequests;
				m_AllowViewSharedFiles = cReceiveHello.AllowViewSharedFiles;
				m_SupportsPartner = m_Software == 20 && m_VersionMajor * 100 + m_VersionMinor >= 103;
				m_SupportsMultipacket = cReceiveHello.SupportsMultipacket;
			}
			m_SupportsWebCache = cReceiveHello.SupportsWebCache;
			m_SupportsWebCacheUDP = (cReceiveHello.WebCacheFlags & 2) != 0;
			m_WebCacheInfoNeeded = (cReceiveHello.WebCacheFlags & 1) != 0;
			m_ServerIP = cReceiveHello.ServerIP;
			m_ServerPort = cReceiveHello.ServerPort;
			if (CKernel.ServersList.Count < 100 && CKernel.Preferences.GetBool("UpdateServerListFromClient"))
			{
				CKernel.ServersList.Add(m_ServerIP, m_ServerPort);
			}
			if (response)
			{
				m_OnConnetionReady();
			}
			return cReceiveHello.ExtendedInfoComplete;
		}

		public void ResponseHello()
		{
			MemoryStream buffer = new MemoryStream();
			bool wcInfoNeeded = m_WebCacheInfoNeeded || m_WebCacheName.Length == 0 || m_LocalMasterKey == null;
			new CSendHello(response: true, buffer, CKernel.ServersList.ActiveServer, wcInfoNeeded);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
			m_OnConnetionReady();
		}

		public void ProcessMultiPacket(byte[] packet)
		{
			CMultipacket cMultipacket = new CMultipacket(new MemoryStream(packet));
			if (!CKernel.SameHash(ref m_UpFileHash, ref cMultipacket.Hash))
			{
				m_UpFileHash = cMultipacket.Hash;
			}
			if (m_UpFileHash != null)
			{
				m_UploadElement = CKernel.FilesList[m_UpFileHash];
			}
			if (m_UploadElement == null)
			{
				MemoryStream buffer = new MemoryStream();
				new CNoFile(buffer, m_UpFileHash);
				m_UpFileHash = null;
				if (connection != null)
				{
					connection.SendPacket(buffer);
				}
				return;
			}
			m_UploadElement.Statistics.IncSessionRequests();
			m_AddPasiveSource(m_UploadElement);
			string fileName = "";
			byte[] array = null;
			if (cMultipacket.FileRequestAsked)
			{
				if (cMultipacket.Parts != null && cMultipacket.Parts.Length == m_UploadElement.File.NumChunks)
				{
					m_UpFileChunks = cMultipacket.Parts;
				}
				fileName = m_UploadElement.File.FileName;
			}
			if (cMultipacket.FileRequestIDAsked)
			{
				if (m_UploadElement.File.FileSize % 9728000 != 0)
				{
					array = m_UploadElement.File.ChunksStatus;
				}
				else
				{
					array = new byte[CHash.GetBadChunksCount(m_UploadElement.File.FileSize)];
					Buffer.BlockCopy(m_UploadElement.File.ChunksStatus, 0, array, 0, m_UploadElement.File.ChunksStatus.Length);
					array[^1] = 3;
				}
			}
			if (cMultipacket.SourceRequestAsked)
			{
				ProcessSourceRequest(null);
			}
			bool flag = false;
			if (cMultipacket.WebCacheName != null)
			{
				m_WebCacheName = cMultipacket.WebCacheName;
				flag = true;
			}
			if (cMultipacket.MasterKey != null)
			{
				m_LocalMasterKey = cMultipacket.MasterKey;
				GenerateWebCacheDownloadID();
				flag = true;
			}
			string webCacheName = "";
			if (m_SupportsWebCache && (m_WebCacheInfoNeeded || flag))
			{
				webCacheName = CKernel.WebCache.Name;
				GenerateWebCacheUploadID();
				m_WebCacheInfoNeeded = false;
			}
			MemoryStream buffer2 = new MemoryStream();
			new CMultipacketAnswer(m_UpFileHash, array, fileName, buffer2, webCacheName, m_RemoteMasterKey);
			if (connection != null)
			{
				connection.SendPacket(buffer2);
			}
			try
			{
				if (m_SupportsPartner && m_SupportsWebCache && !m_CachedBlocksSent && m_WebCacheName == CKernel.WebCache.Name)
				{
					m_CachedBlocksSent = m_SendCachedBlocks();
				}
			}
			catch
			{
			}
		}

		private void GenerateWebCacheUploadID()
		{
			byte[] array = new byte[16];
			byte[] byteArray = CKernel.Preferences.GetByteArray("UserHash");
			for (int i = 0; i < 16; i++)
			{
				array[i] = (byte)(m_RemoteMasterKey[i] ^ byteArray[i]);
			}
			m_WebCacheUploadId = BitConverter.ToUInt32(array, 0);
		}

		private void GenerateWebCacheDownloadID()
		{
			byte[] array = new byte[16];
			CKernel.Preferences.GetByteArray("UserHash");
			for (int i = 0; i < 16; i++)
			{
				array[i] = (byte)(m_LocalMasterKey[i] ^ m_UserHash[i]);
			}
			m_WebCacheDownloadId = BitConverter.ToUInt32(array, 0);
		}

		public void ProcessFileRequest(byte[] packet)
		{
			CFileRequest cFileRequest = new CFileRequest(new MemoryStream(packet));
			if (cFileRequest.FileHash == null)
			{
				return;
			}
			m_UpFileHash = cFileRequest.FileHash;
			_ = cFileRequest.FileHash;
			m_UploadElement = CKernel.FilesList[m_UpFileHash];
			CElement uploadElement = m_UploadElement;
			if (m_UploadElement != null && !m_UploadElement.File.Empty)
			{
				m_UploadElement.Statistics.IncSessionRequests();
				if (cFileRequest.Partes != null && cFileRequest.Partes.Length == m_UploadElement.File.NumChunks)
				{
					m_UpFileChunks = cFileRequest.Partes;
				}
				MemoryStream buffer = new MemoryStream();
				new CFileInfo(m_UpFileHash, m_UploadElement.File.FileName, buffer);
				if (connection != null)
				{
					connection.SendPacket(buffer);
				}
			}
			m_AddPasiveSource(uploadElement);
		}

		private void m_AddPasiveSource(CElement tmpUploadElement)
		{
			if (tmpUploadElement == null || tmpUploadElement.SourcesList == null || tmpUploadElement.File.Completed || tmpUploadElement.File.FileStatus != Protocol.FileState.Ready)
			{
				return;
			}
			if (DownFileHash == null)
			{
				DownFileHash = new byte[16];
				Buffer.BlockCopy(tmpUploadElement.File.FileHash, 0, DownFileHash, 0, 16);
				m_DownloadElement = tmpUploadElement;
				m_DownloadState = Protocol.DownloadState.Connected;
				if (tmpUploadElement.SourcesList.AddSource(this, ignoreMax: false))
				{
					TryDownload();
				}
				else
				{
					m_DownloadState = Protocol.DownloadState.None;
				}
			}
			else if (!CKernel.SameHash(ref DownFileHash, ref tmpUploadElement.File.FileHash))
			{
				AddOtherDownloadFile(CKernel.HashToString(tmpUploadElement.File.FileHash));
			}
		}

		public void AddOtherDownloadFile(string strDownloadFileHash)
		{
			if (m_OtherDownFiles == null)
			{
				m_OtherDownFiles = new StringCollection();
			}
			if (!m_OtherDownFiles.Contains(strDownloadFileHash))
			{
				m_OtherDownFiles.Add(strDownloadFileHash);
			}
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(strDownloadFileHash)];
			if (m_DownloadElement == null)
			{
				m_DownloadElement = CKernel.FilesList[DownFileHash];
			}
			if (cElement != null && m_DownloadElement != null && (int)m_DownloadElement.File.DownPriority < (int)cElement.File.DownPriority && (m_DownloadState == Protocol.DownloadState.OnQueue || m_DownloadState == Protocol.DownloadState.None))
			{
				string value = CKernel.HashToString(m_DownloadElement.File.FileHash);
				m_DownloadElement.SourcesList.RemoveSource(this);
				m_OtherDownFiles.Add(value);
			}
		}

		public void SwapToHigherPriorityFile()
		{
			if (m_OtherDownFiles == null || m_OtherDownFiles.Count == 0 || DownFileHash == null || (m_DownloadState != Protocol.DownloadState.OnQueue && m_DownloadState != Protocol.DownloadState.None))
			{
				return;
			}
			if (m_DownloadElement == null)
			{
				m_DownloadElement = CKernel.FilesList[DownFileHash];
			}
			if (m_DownloadElement == null)
			{
				return;
			}
			bool flag = false;
			StringEnumerator enumerator = m_OtherDownFiles.GetEnumerator();
			try
			{
				while (enumerator.MoveNext())
				{
					string current = enumerator.Current;
					CElement cElement = CKernel.FilesList[CKernel.StringToHash(current)];
					if (cElement != null && (int)m_DownloadElement.File.DownPriority < (int)cElement.File.DownPriority)
					{
						flag = true;
						break;
					}
				}
			}
			finally
			{
				if (enumerator is IDisposable disposable)
				{
					disposable.Dispose();
				}
			}
			if (flag)
			{
				string value = CKernel.HashToString(DownFileHash);
				m_DownloadElement.SourcesList.RemoveSource(this);
				m_OtherDownFiles.Add(value);
			}
		}

		public void SwapToOtherFile()
		{
			if (m_OtherDownFiles == null || m_OtherDownFiles.Count == 0)
			{
				return;
			}
			byte b = 0;
			CElement cElement = null;
			CElement cElement2 = null;
			int num = 0;
			do
			{
				cElement = CKernel.FilesList[CKernel.StringToHash(m_OtherDownFiles[num])];
				if (cElement != null && cElement.SourcesList != null && !cElement.File.Completed && cElement.File.FileStatus == Protocol.FileState.Ready)
				{
					if ((int)cElement.File.DownPriority >= (int)b)
					{
						cElement2 = cElement;
						b = (byte)cElement.File.DownPriority;
					}
					num++;
				}
				else
				{
					m_OtherDownFiles.RemoveAt(num);
				}
			}
			while (num < m_OtherDownFiles.Count && m_OtherDownFiles.Count > 0);
			if (cElement2 != null)
			{
				m_OtherDownFiles.Remove(CKernel.HashToString(cElement2.File.FileHash));
				DownFileHash = new byte[16];
				Buffer.BlockCopy(cElement2.File.FileHash, 0, DownFileHash, 0, 16);
				m_DownloadElement = cElement2;
				m_ClientFileName = "";
				m_DownloadElement.SourcesList.AddSource(this, ignoreMax: false);
				if (connection != null && connection.Connected)
				{
					m_DownloadState = Protocol.DownloadState.Connected;
					TryDownload();
				}
				else
				{
					m_DownloadState = Protocol.DownloadState.None;
				}
			}
		}

		public void ProcessStartUploadRequestPartner(byte[] packet)
		{
			if (m_UploadState == Protocol.UploadState.Uploading)
			{
				return;
			}
			m_UploadState = Protocol.UploadState.OnQueue;
			if (m_SupportsPartner && !m_IsPartner && m_UpFileHash != null && m_UploadElement != null && m_UploadElement.SourcesList != null && DownloadState != Protocol.DownloadState.NoNeededParts && DownloadState != Protocol.DownloadState.None && DateTime.Now - m_BadPartnerTime > new TimeSpan(0, 0, 90, 0) && CKernel.Queue.AllowNewParner())
			{
				m_PartnerStartedTime = DateTime.Now;
				m_TimesPartnerSlow = 0;
				CKernel.Queue.AddPartner(this);
				ushort qR = 1;
				CLog.Log(Constants.Log.Verbose, "Added Partner " + UserName);
				m_SendComment();
				m_SendQREmule(qR);
				if (m_IsPartner && DateTime.Now - m_LastDownloadRequest > new TimeSpan(0, 1, 0))
				{
					TryDownload();
				}
			}
			else
			{
				ProcessStartUploadRequest(packet);
			}
		}

		public void ProcessStartUploadRequest(byte[] packet)
		{
			if (m_UploadState != Protocol.UploadState.Uploading)
			{
				m_UploadState = Protocol.UploadState.OnQueue;
				m_SendComment();
				ushort num = (ushort)((m_UploadElement != null && !m_UploadElement.File.Empty) ? CKernel.Queue.AddClient(this) : 0);
				if (num > 0)
				{
					m_SendQREmule(num);
				}
			}
		}

		public void ProcessRequestFileID(byte[] packet)
		{
			CIDFileChange cIDFileChange = new CIDFileChange(new MemoryStream(packet));
			if (!CKernel.SameHash(ref m_UpFileHash, ref cIDFileChange.FileHash))
			{
				m_UpFileHash = cIDFileChange.FileHash;
				m_UploadElement = CKernel.FilesList[m_UpFileHash];
			}
			if (m_UploadElement == null || m_UploadElement.File.Empty)
			{
				MemoryStream buffer = new MemoryStream();
				new CNoFile(buffer, m_UpFileHash);
				m_UpFileHash = null;
				if (connection != null)
				{
					connection.SendPacket(buffer);
				}
				return;
			}
			MemoryStream buffer2 = new MemoryStream();
			if (m_UploadElement.File.Completed)
			{
				new CFileStatus(m_UpFileHash, null, buffer2);
			}
			else
			{
				new CFileStatus(m_UpFileHash, m_UploadElement.File.ChunksStatus, buffer2);
			}
			if (connection != null)
			{
				connection.SendPacket(buffer2);
			}
		}

		public void ProcessMultiPacketAnswer(byte[] packet)
		{
			MemoryStream memoryStream = new MemoryStream(packet);
			BinaryReader binaryReader = new BinaryReader(memoryStream);
			byte[] fileHash = binaryReader.ReadBytes(16);
			while (binaryReader.PeekChar() >= 0)
			{
				switch (binaryReader.ReadByte())
				{
				case 89:
					ProcessFileInfo(null, fileHash, memoryStream);
					break;
				case 80:
					ProcessChunksStatus(memoryStream, udpConnection: false, fileHash);
					break;
				case 103:
				{
					ushort count = binaryReader.ReadUInt16();
					byte[] bytes = binaryReader.ReadBytes(count);
					m_WebCacheName = Encoding.Default.GetString(bytes);
					m_WebCacheName.Trim();
					m_WebCacheName.ToLower();
					break;
				}
				case 104:
					m_LocalMasterKey = binaryReader.ReadBytes(16);
					GenerateWebCacheDownloadID();
					break;
				}
			}
		}

		public void ProcessFileInfo(byte[] packet, byte[] fileHash, MemoryStream strmPacket)
		{
			if (DownFileHash != null)
			{
				CFileInfo cFileInfo;
				if (packet != null)
				{
					cFileInfo = new CFileInfo(new MemoryStream(packet), ignoreHash: false);
				}
				else
				{
					cFileInfo = new CFileInfo(strmPacket, ignoreHash: true);
					cFileInfo.FileHash = fileHash;
				}
				if (!CKernel.SameHash(ref cFileInfo.FileHash, ref DownFileHash))
				{
					Exception ex = new Exception("File info hash!=DownFileHash");
					throw ex;
				}
				m_ClientFileName = cFileInfo.ClientFileName;
			}
		}

		public void ProcessChunksStatus(byte[] packet, bool udpConnection, byte[] fileHash)
		{
			ProcessChunksStatus(new MemoryStream(packet), udpConnection, fileHash);
		}

		public void ProcessChunksStatus(MemoryStream packet, bool udpConnection, byte[] fileHash)
		{
			if (DownFileHash == null || m_DownloadElement == null)
			{
				return;
			}
			CFileStatus cFileStatus = new CFileStatus(packet, !udpConnection && fileHash == null);
			if (fileHash != null)
			{
				cFileStatus.FileHash = fileHash;
			}
			if (!udpConnection && !CKernel.SameHash(ref DownFileHash, ref cFileStatus.FileHash))
			{
				Exception ex = new Exception("Chunks status: invalid fileHash");
				throw ex;
			}
			if (!CKernel.SameHash(ref DownFileHash, ref m_DownloadElement.File.FileHash))
			{
				m_DownloadElement = CKernel.FilesList[DownFileHash];
			}
			if (CHash.GetChunksCount(m_DownloadElement.File.FileSize) != cFileStatus.nChunks && cFileStatus.nChunks != 0 && m_DownloadElement.File.FileSize % 9728000 == 0 && CHash.GetBadChunksCount(m_DownloadElement.File.FileSize) != cFileStatus.nChunks)
			{
				m_DownFileChunks = null;
				Exception ex2 = new Exception("Received chunks numer does not match with file chunks number\n");
				throw ex2;
			}
			if (m_DownloadElement.SourcesList != null)
			{
				m_DownloadElement.SourcesList.RemoveChunksAvaibility(m_DownFileChunks);
			}
			uint chunksCount = CHash.GetChunksCount(m_DownloadElement.File.FileSize);
			if (cFileStatus.Chunks == null)
			{
				if (m_DownFileChunks == null || m_DownFileChunks.Length != chunksCount)
				{
					m_DownFileChunks = new byte[chunksCount];
				}
				for (int i = 0; i != m_DownFileChunks.Length; i++)
				{
					m_DownFileChunks[i] = 3;
				}
			}
			else
			{
				if (m_DownFileChunks == null || m_DownFileChunks.Length != chunksCount)
				{
					m_DownFileChunks = new byte[chunksCount];
				}
				Buffer.BlockCopy(cFileStatus.Chunks, 0, m_DownFileChunks, 0, (int)chunksCount);
			}
			if (cFileStatus.nChunks > 0)
			{
				m_DownloadState = Protocol.DownloadState.NoNeededParts;
				for (int j = 0; j != m_DownFileChunks.Length; j++)
				{
					if (m_DownFileChunks[j] == 3 && (m_DownloadElement.File.ChunksStatus.Length == 0 || m_DownloadElement.File.ChunksStatus[j] != 3))
					{
						m_DownloadState = Protocol.DownloadState.OnQueue;
						break;
					}
				}
			}
			else
			{
				m_DownloadState = Protocol.DownloadState.OnQueue;
			}
			if (m_DownloadElement.SourcesList != null)
			{
				m_DownloadElement.SourcesList.AddChunksAvaibility(m_DownFileChunks);
			}
			if (udpConnection)
			{
				return;
			}
			if (m_DownloadElement.File.HashSetNeeded() && m_DownloadState != Protocol.DownloadState.NoNeededParts)
			{
				m_DownloadState = Protocol.DownloadState.ReqestHashSet;
				MemoryStream buffer = new MemoryStream();
				new CHashSetRequest(DownFileHash, buffer);
				if (connection != null)
				{
					connection.SendPacket(buffer);
				}
			}
			else if (m_DownloadState != Protocol.DownloadState.NoNeededParts)
			{
				MemoryStream buffer2 = new MemoryStream();
				if ((m_SupportsPartner && m_DownloadState != Protocol.DownloadState.NoNeededParts && CKernel.Queue.AllowNewParner()) || (m_IsPartner && m_SupportsPartner))
				{
					new CStartDownloadPartner(buffer2, DownFileHash);
				}
				else
				{
					new CStartDownload(buffer2, DownFileHash);
				}
				if (connection != null)
				{
					connection.SendPacket(buffer2);
				}
			}
		}

		public void ProcessHashSet(byte[] packet)
		{
			if (DownFileHash == null)
			{
				return;
			}
			if (m_DownloadElement.File.HashSetNeeded())
			{
				new CHashSetResponse(new MemoryStream(packet), ref m_DownloadElement.File);
			}
			m_DownloadState = Protocol.DownloadState.OnQueue;
			if (!m_DownloadElement.File.HashSetNeeded())
			{
				MemoryStream buffer = new MemoryStream();
				new CStartDownload(buffer, DownFileHash);
				if (connection != null)
				{
					connection.SendPacket(buffer);
				}
			}
		}

		public void FileNotFound(byte[] packet)
		{
			m_ClientFileName = CKernel.Globalization["FILE_NOT_FOUND"];
			Protocol.DownloadState downloadState = m_DownloadState;
			m_DownloadState = Protocol.DownloadState.None;
			if (packet.Length != 16)
			{
				Exception ex = new Exception("Invalid packet size");
				throw ex;
			}
			if (!CKernel.SameHash(ref DownFileHash, ref packet))
			{
				DownFileHash = packet;
			}
			if (DownFileHash != null && m_DownloadElement == null)
			{
				m_DownloadElement = CKernel.FilesList[DownFileHash];
			}
			if (m_DownloadElement != null && m_DownloadElement.SourcesList != null)
			{
				if (downloadState == Protocol.DownloadState.Downloading)
				{
					m_CleanDownloadBlocks();
					m_LastDownloadRequest = DateTime.Now;
					m_DownloadSpeeds.Clear();
					m_DownloadSpeed = 0f;
					m_QRDownload = 0u;
				}
				m_DownloadElement.SourcesList.RemoveSource(this);
			}
		}

		public void ProcessIDChange(byte[] packet)
		{
			CIDClientChange cIDClientChange = new CIDClientChange(new MemoryStream(packet));
			if (cIDClientChange.NewID < 16777216)
			{
				CServer cServer = CKernel.ServersList[cIDClientChange.ServerID, 0];
				if (cServer != null)
				{
					m_ID = cIDClientChange.NewID;
					m_ServerIP = cIDClientChange.ServerID;
					m_ServerPort = cServer.Port;
				}
				return;
			}
			if (connection != null)
			{
				m_ID = connection.IP;
			}
			CServer cServer2 = CKernel.ServersList[cIDClientChange.ServerID, 0];
			if (cServer2 != null)
			{
				m_ServerIP = cIDClientChange.ServerID;
				m_ServerPort = cServer2.Port;
			}
		}

		public void ProcessComment(byte[] packet)
		{
			CComment cComment = new CComment(new MemoryStream(packet));
			m_Comment = cComment.comment;
			m_Rating = cComment.rating;
			if (m_DownloadElement == null && DownFileHash != null)
			{
				m_DownloadElement = CKernel.FilesList[DownFileHash];
			}
			if (m_DownloadElement != null && m_DownloadElement.Comments != null)
			{
				m_DownloadElement.Comments.NewComment(m_UserName, m_Rating, m_Comment);
			}
		}

		public void ProcessChatMessage(byte[] packet)
		{
			if (m_FriendLevel == Constants.FriendLevel.NoFriend && CKernel.Preferences.GetBool("ReceiveMessageFromFriendOnly"))
			{
				return;
			}
			CClientMessage cClientMessage = new CClientMessage(new MemoryStream(packet));
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("http://") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("https://") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf(".com") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf(".info") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf(".net") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("ed2k://") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("share") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("lolita") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("penis") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("pen1s") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("viagra") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("v1agra") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("www") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("sex") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("porn") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("crack") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("virus") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("troyen") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("no up") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("noup") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("l33cher") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("ketamine") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("emule mod") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("riaa") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("agent") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("peerfactor") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("advises") >= 0)
			{
				m_IsSpammer = true;
			}
			if (m_FirstMessage && cClientMessage.Message.ToLower().IndexOf("candide") >= 0)
			{
				m_IsSpammer = true;
			}
			if (!m_IsSpammer)
			{
				bool flag = false;
				if (cClientMessage.Message.ToLower().IndexOf("automated message") >= 0)
				{
					flag = true;
				}
				if (cClientMessage.Message.ToLower().IndexOf("automated warning") >= 0)
				{
					flag = true;
				}
				if (cClientMessage.Message.ToLower().IndexOf("your client has an infinite queue") >= 0)
				{
					flag = true;
				}
				if (cClientMessage.Message.ToLower().IndexOf("automessage") >= 0)
				{
					flag = true;
				}
				if (cClientMessage.Message.ToLower().IndexOf("banreason") >= 0)
				{
					flag = true;
				}
				if (cClientMessage.Message.ToLower().IndexOf("auto message") >= 0)
				{
					flag = true;
				}
				if (flag)
				{
					CKernel.Queue.RemoveClient(this);
					return;
				}
				CKernel.NewChatMessage(this, cClientMessage.Message);
				m_FirstMessage = false;
			}
		}

		public void SendChatMessage(string message)
		{
			if (connection != null)
			{
				MemoryStream buffer;
				if (m_ChatMessages != null)
				{
					StringEnumerator enumerator = m_ChatMessages.GetEnumerator();
					try
					{
						while (enumerator.MoveNext())
						{
							string current = enumerator.Current;
							buffer = new MemoryStream();
							new CClientMessage(buffer, current);
							connection.SendPacket(buffer);
						}
					}
					finally
					{
						if (enumerator is IDisposable disposable)
						{
							disposable.Dispose();
						}
					}
					m_ChatMessages.Clear();
					m_ChatMessages = null;
				}
				buffer = new MemoryStream();
				if (message.Length > 0)
				{
					new CClientMessage(buffer, message);
					connection.SendPacket(buffer);
				}
			}
			else
			{
				if (m_ChatMessages == null)
				{
					m_ChatMessages = new StringCollection();
				}
				m_ChatMessages.Add(message);
				Connect();
			}
		}

		public void SendHashSet()
		{
			CElement cElement = CKernel.FilesList[m_UpFileHash];
			if (cElement != null)
			{
				MemoryStream buffer = new MemoryStream();
				new CHashSetResponse(buffer, cElement.File);
				if (connection != null)
				{
					connection.SendPacket(buffer);
				}
			}
		}

		public void RequestBlocks()
		{
			if (m_DownloadElement == null)
			{
				if (DownFileHash == null)
				{
					return;
				}
				m_DownloadElement = CKernel.FilesList[DownFileHash];
			}
			if (m_DownloadElement.SourcesList != null)
			{
				if (!m_DownloadElement.SourcesList.Contains(this))
				{
					m_DownloadElement.SourcesList.AddSource(this, ignoreMax: true);
				}
				m_DownloadState = Protocol.DownloadState.Downloading;
				int chunk = m_DownloadElement.SourcesList.SelectChunk(m_DownFileChunks, m_LastChunkRequested);
				if (m_SupportsWebCache && CKernel.WebCache.RuningOK && m_ID > 16777216 && !m_IsPartner && !CKernel.WebCache.WebCacheMaxErrors && (CKernel.WebCache.AllowNewTransfer || IsDownloadingFromWebCache) && (m_Port == 80 || m_Port == 21 || m_Port == 443 || m_Port == 563 || m_Port == 70 || m_Port == 210 || (m_Port >= 1025 && m_Port <= ushort.MaxValue)) && m_DownloadElement.SourcesList.OtherClientsSameProxyInterestedOn(chunk))
				{
					m_WebCacheDowloadedBlocks = 0;
					m_WebCacheDownErrors = 0;
					m_RequestBlocksWebCache(chunk);
				}
				else
				{
					m_RequestBlocks();
				}
			}
		}

		private void m_RequestBlocksWebCache(int chunk)
		{
			CFileBlock cFileBlock = new CFileBlock();
			uint start = 0u;
			uint end = 0u;
			if (chunk == -1)
			{
				chunk = m_DownloadElement.SourcesList.SelectChunk(m_DownFileChunks, m_LastChunkRequested);
			}
			if (chunk >= 0 && m_DownloadElement.File.GetNewBlockInChunk((uint)chunk, ref start, ref end))
			{
				cFileBlock.start = start;
				cFileBlock.end = end;
				cFileBlock.FileHash = m_DownloadElement.File.FileHash;
				cFileBlock.position = start;
				m_LastChunkRequested = chunk;
			}
			if (cFileBlock.start == 0 && cFileBlock.end == 0)
			{
				if (m_DownloadBlocks.Count == 0)
				{
					bool flag = m_OtherDownFiles != null && m_OtherDownFiles.Count > 0;
					CancelDownloadTransfer(cleaningFromsourcesList: false);
					if (!flag)
					{
						m_DownloadState = Protocol.DownloadState.NoNeededParts;
					}
				}
				return;
			}
			try
			{
				m_DownloadBlocks.Add(cFileBlock);
				if (m_WebCacheClientConnection == null)
				{
					m_WebCacheClientConnection = new CWebCacheClientConnection(CKernel.WebCache.IP, CKernel.WebCache.Port, this);
				}
				m_RemoteSlaveKey = new byte[16];
				Random random = new Random();
				random.NextBytes(m_RemoteSlaveKey);
				byte[] array = new byte[16];
				for (int i = 0; i < 16; i++)
				{
					array[i] = (byte)(m_RemoteMasterKey[i] ^ m_RemoteSlaveKey[i]);
				}
				m_ARC4Encoder = new CMARC4Decoder(array);
				string text = Convert.ToBase64String(m_RemoteSlaveKey);
				text = text.Replace("/", "_");
				text = text.TrimEnd(new char[1] { '=' });
				byte[] inArray = m_ARC4Encoder.Decript(DownFileHash);
				string text2 = Convert.ToBase64String(inArray);
				text2 = text2.Replace("/", "_");
				text2 = text2.TrimEnd(new char[1] { '=' });
				uint num = 0u;
				if (connection == null)
				{
					if (m_ID <= 16777216)
					{
						OnDisconnectWebCacheDown(0);
						return;
					}
					num = m_ID;
				}
				else
				{
					num = connection.IP;
				}
				string text3 = new IPAddress(num).ToString();
				m_WebCacheDowloadedBlocks++;
				_ = "http://" + text3 + ":" + m_Port + "/encryptedData/" + cFileBlock.start + "-" + cFileBlock.end + "/" + text2 + ".htm";
				if (!m_WebCacheClientConnection.GetURL(text3 + ":" + m_Port, text, cFileBlock.start, cFileBlock.end, text2, m_WebCacheDownloadId))
				{
					OnDisconnectWebCacheDown(0);
				}
			}
			catch
			{
				OnDisconnectWebCacheDown(0);
			}
		}

		private void m_RequestBlocks()
		{
			uint start = 0u;
			uint end = 0u;
			int num = 0;
			CFileBlock[] array = new CFileBlock[3];
			for (uint num2 = 0u; num2 != 3; num2++)
			{
				array[num2] = new CFileBlock();
				num = (m_LastChunkRequested = m_DownloadElement.SourcesList.SelectChunk(m_DownFileChunks, m_LastChunkRequested));
				if (num < 0)
				{
					continue;
				}
				bool flag = m_DownloadElement.File.GetNewBlockInChunk((uint)num, ref start, ref end);
				if (!flag && m_DownloadElement.SourcesList.GetDownloadingClients() < 8)
				{
					m_LastChunkRequested = -1;
					flag = m_DownloadElement.File.GetRequestingBlock(ref start, ref end, array);
				}
				if (flag)
				{
					array[num2].start = start;
					array[num2].end = end;
					array[num2].FileHash = m_DownloadElement.File.FileHash;
					array[num2].position = start;
					m_DownloadBlocks.Add(array[num2]);
					if (end != 0)
					{
					}
				}
			}
			if (array[0].start == 0 && array[0].end == 0)
			{
				if (m_DownloadBlocks.Count == 0)
				{
					bool flag2 = m_OtherDownFiles != null && m_OtherDownFiles.Count > 0;
					CancelDownloadTransfer(cleaningFromsourcesList: false);
					if (!flag2)
					{
						m_DownloadState = Protocol.DownloadState.NoNeededParts;
					}
				}
			}
			else
			{
				MemoryStream buffer = new MemoryStream();
				new CFileBlockRequest(buffer, DownFileHash, ref array[0], ref array[1], ref array[2]);
				if (connection != null)
				{
					connection.SendPacket(buffer);
				}
			}
		}

		public virtual void ReceiveBlockWebCache(uint start, uint end, byte[] packet)
		{
			m_DownloadedBytes += (uint)packet.Length;
			CKernel.WebCache.ResetWebCacheErrors();
			CReceivedBlock cReceivedBlock = new CReceivedBlock();
			cReceivedBlock.Start = start;
			cReceivedBlock.End = end;
			cReceivedBlock.FileHash = DownFileHash;
			byte[] data = m_ARC4Encoder.Decript(packet);
			cReceivedBlock.Data = data;
			m_ProcessReceivedBlock(cReceivedBlock);
		}

		public void ReceiveBlock(byte[] packet)
		{
			MemoryStream buffer = new MemoryStream(packet);
			CReceivedBlock cReceivedBlock = new CReceivedBlock(buffer);
			buffer = null;
			m_DownloadedBytes += cReceivedBlock.End - cReceivedBlock.Start;
			if (m_DownloadBlocks.Count > 0 && CKernel.SameHash(ref DownFileHash, ref cReceivedBlock.FileHash))
			{
				m_ProcessReceivedBlock(cReceivedBlock);
			}
		}

		public void ReceiveCompressedBlock(byte[] packet)
		{
			MemoryStream buffer = new MemoryStream(packet);
			CReceivedCompressedBlock cReceivedCompressedBlock = new CReceivedCompressedBlock(ref buffer);
			if (CKernel.SameHash(ref DownFileHash, ref cReceivedCompressedBlock.FileHash))
			{
				m_ProcessCompressedBlock(cReceivedCompressedBlock);
			}
		}

		public float UpdateDownloadSpeed()
		{
			if (m_DownloadSpeeds.Count >= 30)
			{
				m_DownloadSpeeds.RemoveAt(0);
			}
			m_DownloadSpeeds.Add(m_DownloadedBytes - m_DownloadBytesLastSecond);
			m_DownloadBytesLastSecond = m_DownloadedBytes;
			m_TimeStampDownload = DateTime.Now;
			uint num = 0u;
			foreach (object downloadSpeed in m_DownloadSpeeds)
			{
				uint num2 = (uint)downloadSpeed;
				num += num2;
			}
			m_DownloadSpeed = num / m_DownloadSpeeds.Count;
			return m_DownloadSpeed;
		}

		public void ProcessRequestParts(byte[] packet)
		{
			if (m_UploadState != Protocol.UploadState.Uploading)
			{
				return;
			}
			CFileBlockRequest cFileBlockRequest = new CFileBlockRequest(new MemoryStream(packet));
			foreach (CFileBlock requestedBlock in cFileBlockRequest.RequestedBlocks)
			{
				bool flag = false;
				if (m_SendingBlock != null && m_SendingBlock.start == requestedBlock.start)
				{
					continue;
				}
				lock (m_UploadBlocks.SyncRoot)
				{
					foreach (CFileBlock uploadBlock in m_UploadBlocks)
					{
						if (uploadBlock.start == requestedBlock.start)
						{
							flag = true;
							break;
						}
					}
				}
				if (!flag)
				{
					m_UploadBlocks.Add(requestedBlock);
				}
			}
		}

		public bool ProcessRequestPartsWebCache(CWebCacheServerConnection wcConnection, uint start, uint end, string strEncHash, string localSlaveKey)
		{
			if (!m_SupportsWebCache || m_LocalMasterKey == null || localSlaveKey.Length == 0 || m_UploadState != Protocol.UploadState.Uploading || !m_ShouldAllowNewWebCacheBlock())
			{
				return false;
			}
			byte[] data = Convert.FromBase64String(strEncHash.Replace('_', '/') + "==");
			m_LocalSlaveKey = Convert.FromBase64String(localSlaveKey.Replace('_', '/') + "==");
			if (m_UploadState != Protocol.UploadState.Uploading)
			{
				return false;
			}
			byte[] array = new byte[16];
			for (int i = 0; i < 16; i++)
			{
				array[i] = (byte)(m_LocalSlaveKey[i] ^ m_LocalMasterKey[i]);
			}
			m_ARC4Decoder = new CMARC4Decoder(array);
			byte[] Hash = m_ARC4Decoder.Decript(data);
			if (!CKernel.SameHash(ref m_UpFileHash, ref Hash))
			{
				return false;
			}
			m_WebCacheServerConnection = wcConnection;
			CFileBlock cFileBlock = new CFileBlock();
			cFileBlock.start = start;
			cFileBlock.end = end;
			cFileBlock.FileHash = Hash;
			cFileBlock.compressed = false;
			bool flag = false;
			foreach (CFileBlock uploadBlock in m_UploadBlocks)
			{
				if (uploadBlock.start == cFileBlock.start)
				{
					flag = true;
					break;
				}
			}
			if (!flag)
			{
				m_UploadBlocks.Add(cFileBlock);
			}
			return true;
		}

		public void ProcessOutOfParts()
		{
			m_CleanDownloadBlocks();
			m_DownloadSpeeds.Clear();
			m_DownloadSpeed = 0f;
			m_DownloadState = Protocol.DownloadState.OnQueue;
			if (DownFileHash != null)
			{
				MemoryStream buffer = new MemoryStream();
				new CStartDownload(buffer, DownFileHash);
				if (connection != null)
				{
					connection.SendPacket(buffer);
				}
			}
		}

		public void ProcessSharedListRequest()
		{
			MemoryStream buffer = new MemoryStream();
			new CSharedFiles(buffer, CKernel.FilesList);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
		}

		public void ProcessSharedListResponse(byte[] packet)
		{
			m_SharedFilesRequested = false;
			CSearcher cSearcher = new CSearcher();
			int num = ++CKernel.LastSearch;
			CKernel.Searchs.Add(num, cSearcher);
			CKernel.NewSearchTab(num, m_UserName);
			new CServerSearchResults(new MemoryStream(packet), cSearcher, esUDP: false);
		}

		public void RequestSharedList()
		{
			if (connection != null)
			{
				m_SharedFilesRequested = false;
				MemoryStream buffer = new MemoryStream();
				new CAskSharedFiles(buffer);
				connection.SendPacket(buffer);
			}
			else
			{
				m_SharedFilesRequested = true;
				Connect();
			}
		}

		public void SendEmuleHello(bool isResponse)
		{
			MemoryStream buffer = new MemoryStream();
			new CMuleHello(buffer, isResponse);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
		}

		public void ProcessEmuleHello(byte[] packet, bool isResponse)
		{
			MemoryStream buffer = new MemoryStream(packet);
			CMuleHello cMuleHello = new CMuleHello(buffer);
			m_UDPPort = cMuleHello.PortUDP;
			m_SourceExchangeVersion = cMuleHello.VersionSourceExchange;
			try
			{
				m_VersionMinor = Convert.ToUInt32(cMuleHello.VersioneMule.ToString("X"));
			}
			catch
			{
				m_VersionMinor = cMuleHello.VersioneMule;
			}
			m_VersionMajor = 0u;
			m_VersionRevision = 0u;
			m_EmuleProtocol = true;
			m_Software = cMuleHello.IDClientCompatible;
			if (cMuleHello.ModVersion.Length > 0)
			{
				m_ModVersion = cMuleHello.ModVersion;
			}
			if (m_Software == 20)
			{
				m_VersionMinor = cMuleHello.VersionLphant;
			}
			m_VersionUDP = cMuleHello.VersionUDP;
			m_VersionComments = cMuleHello.VersionComments;
			m_VersionCompression = cMuleHello.VersionCompression;
			m_VersionExtendedRequest = cMuleHello.VersionExtendedRequests;
			if (!isResponse)
			{
				SendEmuleHello(isResponse: true);
			}
		}

		public void ProcessEmuleQR(byte[] packet)
		{
			m_QRDonwloadPrev = m_QRDownload;
			m_QRDownload = BitConverter.ToUInt16(packet, 0);
			packet = null;
		}

		public void ProcessQR(byte[] packet)
		{
			BinaryReader binaryReader = new BinaryReader(new MemoryStream(packet));
			m_QRDonwloadPrev = m_QRDownload;
			m_QRDownload = binaryReader.ReadUInt32();
		}

		public void ProcessUDPReask(ushort QR)
		{
			m_QRDonwloadPrev = m_QRDownload;
			m_QRDownload = QR;
			m_LastDownloadRequest = DateTime.Now;
			m_AskingUDP = false;
		}

		public void ProcessSourceRequest(byte[] packet)
		{
			byte[] fileHash;
			if (packet != null)
			{
				MemoryStream memoryStream = new MemoryStream(packet);
				CRequestSourceExchange cRequestSourceExchange = new CRequestSourceExchange(memoryStream);
				fileHash = cRequestSourceExchange.FileHash;
				memoryStream.Close();
				memoryStream = null;
			}
			else
			{
				fileHash = m_UpFileHash;
			}
			MemoryStream buffer = new MemoryStream();
			CSourceExchangeResponse cSourceExchangeResponse = new CSourceExchangeResponse(buffer, fileHash, m_ID, m_Port, m_SourceExchangeVersion);
			if (cSourceExchangeResponse.nSources > 0 && connection != null)
			{
				connection.SendPacket(buffer);
			}
		}

		public void ProcessSources(byte[] packet)
		{
			try
			{
				CSourceExchangeResponse cSourceExchangeResponse = new CSourceExchangeResponse(new MemoryStream(packet), m_SourceExchangeVersion);
				CElement cElement = CKernel.FilesList[cSourceExchangeResponse.FileHash];
				if (cElement != null && cElement.File != null && !cElement.File.Completed)
				{
					CKernel.ClientsList.AddClientsToFile(cSourceExchangeResponse.Sources, cSourceExchangeResponse.FileHash);
				}
			}
			catch
			{
			}
		}

		public void CancelUploadTransfer(bool enqueue)
		{
			CKernel.Queue.RemoveUpload(this, enqueue);
			if (m_SupportsPartner)
			{
				CLog.Log(Constants.Log.Verbose, "Cancelled upload with partener enabled client");
			}
			m_IsPartner = false;
			m_UploadedBytesAcumul += m_UploadedBytes;
			m_UploadedBytes = 0u;
			m_LastSentBytes = 0;
			m_AverageBytesSum = 0;
			m_UploadSpeeds.Clear();
			m_UploadSpeed = 0f;
			m_UploadBlocks.Clear();
			m_SendingBlock = null;
			m_UploadDataPackets.Clear();
		}

		public void StartUpload()
		{
			m_StartUploadTransferTime = DateTime.Now;
			if (connection != null && connection.Connected)
			{
				m_UploadState = Protocol.UploadState.Uploading;
				m_UploadedBytes = 0u;
				MemoryStream buffer = new MemoryStream();
				new CStartUpload(buffer);
				if (connection != null)
				{
					connection.SendPacket(buffer);
				}
			}
			else
			{
				m_UploadState = Protocol.UploadState.Connecting;
				Connect();
			}
		}

		public void RemoveDownload()
		{
			if (m_DownloadState == Protocol.DownloadState.Downloading)
			{
				CancelDownloadTransfer(cleaningFromsourcesList: true);
			}
			CKernel.SourcesOld.AddClient(this);
			m_DownloadElement = null;
			m_DownloadState = Protocol.DownloadState.None;
		}

		public virtual void OnDisconnectWebCacheDown(int reason)
		{
			m_WebCacheClientConnection = null;
			CLog.Log(Constants.Log.Verbose, "Webcache download failed, reason: " + reason, "errors: " + m_WebCacheDownErrors);
			m_CleanDownloadBlocks();
			m_DownloadSpeeds.Clear();
			m_DownloadSpeed = 0f;
			m_QRDownload = 0u;
			if (m_DownloadState != Protocol.DownloadState.Downloading)
			{
				return;
			}
			CLog.Log(Constants.Log.Verbose, "Error downloading via WebCache");
			if (connection != null && connection.Connected)
			{
				m_WebCacheDownErrors++;
				if (m_WebCacheDowloadedBlocks == 1 || m_WebCacheDownErrors == 20)
				{
					CKernel.WebCache.IncWebCacheErrors();
					CLog.Log(Constants.Log.Verbose, "Trying a eDonkey normal download with" + m_UserName);
					m_RequestBlocks();
				}
				else
				{
					m_RequestBlocksWebCache(-1);
				}
			}
			else
			{
				m_DownloadState = Protocol.DownloadState.OnQueue;
			}
		}

		public void OnDisconnectWebCache(int reason)
		{
			m_WebCacheServerConnection = null;
			if (m_UploadState == Protocol.UploadState.Uploading && IsUploadingToWebCache && reason != 3)
			{
				CancelUploadTransfer(enqueue: true);
			}
		}

		public void OnDisconnect(byte reason)
		{
			connection = null;
			if (m_SharedFilesRequested)
			{
				CLog.Log(Constants.Log.Notify, "CLI_DONT_SEND_SHARED", m_UserName);
			}
			m_SharedFilesRequested = false;
			if (m_ChatMessages != null)
			{
				m_ChatMessages.Clear();
				m_ChatMessages = null;
			}
			if (m_UploadState == Protocol.UploadState.Uploading)
			{
				if (IsUploadingToWebCache)
				{
					CLog.Log(Constants.Log.Verbose, "desconectado, uploading to webcache");
					CancelUploadTransfer(enqueue: true);
				}
				else
				{
					CancelUploadTransfer(enqueue: true);
				}
			}
			if (m_UploadState == Protocol.UploadState.Connecting || m_UploadState == Protocol.UploadState.WaitCallBack)
			{
				CancelUploadTransfer(enqueue: false);
			}
			if (m_DownloadState == Protocol.DownloadState.Connecting || m_DownloadState == Protocol.DownloadState.WaitCallBack)
			{
				if (m_ConexionTries < 2 && reason == 1)
				{
					Connect();
				}
				else
				{
					m_ConexionTries = 0;
					m_DownloadState = Protocol.DownloadState.None;
					if (DownFileHash != null)
					{
						if (m_OtherDownFiles != null)
						{
							m_OtherDownFiles.Clear();
						}
						m_OtherDownFiles = null;
						if (m_DownloadElement == null)
						{
							m_DownloadElement = CKernel.FilesList[DownFileHash];
						}
						if (m_DownloadElement != null && m_DownloadElement.SourcesList != null)
						{
							m_DownloadElement.SourcesList.RemoveSource(this);
						}
					}
				}
			}
			if (m_DownloadState == Protocol.DownloadState.Connected)
			{
				m_DownloadState = Protocol.DownloadState.None;
				if (m_DownloadElement == null)
				{
					m_DownloadElement = CKernel.FilesList[DownFileHash];
				}
				if (m_DownloadElement != null && m_DownloadElement.SourcesList != null)
				{
					m_DownloadElement.SourcesList.RemoveSource(this);
				}
			}
			if (m_DownloadState == Protocol.DownloadState.Downloading)
			{
				m_CleanDownloadBlocks();
				m_LastDownloadRequest = DateTime.Now;
				m_DownloadSpeeds.Clear();
				m_DownloadSpeed = 0f;
				m_QRDownload = 0u;
				m_DownloadState = Protocol.DownloadState.OnQueue;
			}
			if (m_DownloadBlocks.Count > 0)
			{
				m_CleanDownloadBlocks();
				m_DownloadSpeeds.Clear();
				m_DownloadSpeed = 0f;
				m_QRDownload = 0u;
			}
			CKernel.ClientsList.IsClientNeeded(this);
		}

		public void Connect()
		{
			m_ConexionTries++;
			if (m_ID > 16777216)
			{
				if (connection == null)
				{
					connection = new CConnection(m_ID, m_Port, this);
				}
				else
				{
					connection.ReOpenConnection();
				}
				MemoryStream buffer = new MemoryStream();
				bool wcInfoNeeded = m_WebCacheInfoNeeded || m_WebCacheName.Length == 0 || m_LocalMasterKey == null;
				new CSendHello(response: false, buffer, CKernel.ServersList.ActiveServer, wcInfoNeeded);
				if (connection != null)
				{
					connection.SendPacket(buffer);
					connection.Connect();
				}
			}
			else
			{
				m_CallBackTime = DateTime.Now;
				if (m_DownloadState == Protocol.DownloadState.Connecting)
				{
					m_DownloadState = Protocol.DownloadState.WaitCallBack;
				}
				if (m_UploadState == Protocol.UploadState.Connecting)
				{
					m_UploadState = Protocol.UploadState.WaitCallBack;
				}
				if (CKernel.ServersList.IsTheActiveServer(m_ServerIP, m_ServerPort))
				{
					CKernel.ServersList.ActiveServer.RequestCallBack(m_ID);
				}
			}
		}

		public void OnConnected()
		{
		}

		public int SendBlockData(int maxSend)
		{
			CConnection cConnection = ((!IsUploadingToWebCache) ? connection : m_WebCacheServerConnection);
			try
			{
				m_AverageBytesSum += m_LastSentBytes;
				m_UploadSpeeds.Add(m_LastSentBytes);
				if (m_UploadSpeeds.Count > 500)
				{
					m_AverageBytesSum -= (int)m_UploadSpeeds[0];
					m_UploadSpeeds.RemoveAt(0);
				}
				if (m_UploadSpeeds.Count > 10)
				{
					m_UploadSpeed = 10 * m_AverageBytesSum / m_UploadSpeeds.Count;
				}
				else
				{
					m_UploadSpeed = 0f;
				}
				m_LastSentBytes = 0;
				if (m_ShouldCancelUpload())
				{
					return 0;
				}
				if (cConnection == null || cConnection.Sending || !cConnection.Connected)
				{
					return 0;
				}
				if (m_UploadDataPackets.Count == 0 && m_UploadBlocks.Count != 0 && !m_CreateDataPackets())
				{
					return 0;
				}
				if (m_UploadDataPackets.Count == 0 && cConnection.GetNextFreedPacketSize() == 0)
				{
					return 0;
				}
				m_BytesSentAcumul += maxSend;
				int nextFreedPacketSize = cConnection.GetNextFreedPacketSize();
				while (m_BytesSentAcumul >= nextFreedPacketSize && (nextFreedPacketSize > 0 || m_UploadDataPackets.Count > 0 || m_UploadBlocks.Count > 0))
				{
					int num = cConnection.FreeDataBlock();
					m_BytesSentAcumul -= num;
					m_UploadedBytes += (uint)num;
					if (num == 0 && m_UploadDataPackets.Count > 0)
					{
						cConnection.SendDataPacket((MemoryStream)m_UploadDataPackets[0]);
						m_UploadDataPackets.RemoveAt(0);
						num = cConnection.FreeDataBlock();
						m_BytesSentAcumul -= num;
						m_UploadedBytes += (uint)num;
					}
					if (m_UploadDataPackets.Count <= 0 && m_UploadBlocks.Count > 0)
					{
						m_CreateDataPackets();
					}
					nextFreedPacketSize = cConnection.GetNextFreedPacketSize();
				}
				m_LastSentBytes = maxSend;
				if (m_UploadElement != null)
				{
					m_UploadElement.Statistics.IncSessionUpload((uint)m_LastSentBytes);
				}
				return maxSend;
			}
			catch
			{
				CancelUploadTransfer(enqueue: false);
				CKernel.FilesList.RemoveSharedFileIfNotExists(m_UpFileHash);
				return 0;
			}
		}

		private bool m_UseExtendedProtocol()
		{
			if (m_EmuleProtocol)
			{
				return CKernel.Preferences.GetBool("UseEmuleProtocol");
			}
			return false;
		}

		private void m_SendComment()
		{
			if (m_EmuleProtocol && !m_SentComment && m_VersionComments > 0 && m_UploadElement.File.HasComment)
			{
				MemoryStream buffer = new MemoryStream();
				new CComment(buffer, m_UploadElement.File.Rating, m_UploadElement.File.Comment);
				if (connection != null)
				{
					connection.SendPacket(buffer);
				}
				m_SentComment = true;
			}
		}

		private void m_SendRequestFileMultipacket(bool requestSources)
		{
			MemoryStream buffer = new MemoryStream();
			string webCacheName = "";
			byte[] parts = ((!m_EmuleProtocol || m_VersionExtendedRequest <= 0) ? null : m_DownloadElement.File.ChunksStatus);
			if (m_SupportsWebCache && m_WebCacheInfoNeeded)
			{
				webCacheName = CKernel.WebCache.Name;
				GenerateWebCacheUploadID();
				m_WebCacheInfoNeeded = false;
			}
			new CMultipacket(DownFileHash, parts, requestSources, buffer, webCacheName, m_RemoteMasterKey);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
		}

		private void m_SendRequestFile()
		{
			m_LastDownloadRequest = DateTime.Now;
			m_DownloadTries++;
			if (DownFileHash == null)
			{
				return;
			}
			m_DownloadElement = CKernel.FilesList[DownFileHash];
			if (m_DownloadElement != null)
			{
				bool flag = m_AllowSourceExchangeRequest();
				if (flag)
				{
					m_LastSourcesRequest = DateTime.Now;
					m_DownloadElement.SourcesList.SetLastSourceExchangeRequest();
				}
				if (m_SupportsMultipacket)
				{
					m_SendRequestFileMultipacket(flag);
				}
				else
				{
					m_SendRequestFileSimple(flag);
				}
			}
		}

		private void m_SendRequestFileSimple(bool requestSources)
		{
			MemoryStream memoryStream = new MemoryStream();
			if (m_EmuleProtocol && m_VersionExtendedRequest > 0)
			{
				new CFileRequest(DownFileHash, m_DownloadElement.File.ChunksStatus, memoryStream);
			}
			else
			{
				new CFileRequest(DownFileHash, null, memoryStream);
			}
			memoryStream.Seek(0L, SeekOrigin.End);
			new CIDFileChange(DownFileHash, memoryStream);
			if (m_Software == 50 && m_DownloadElement.File.CrumbsHashSetNeeded() && m_DownloadElement.SourcesList != null && DateTime.Now - m_DownloadElement.SourcesList.LastCrumbsetRequest > new TimeSpan(0, 20, 0))
			{
				m_DownloadElement.SourcesList.LastCrumbsetRequest = DateTime.Now;
				memoryStream.Seek(0L, SeekOrigin.End);
				new CCrumbSetRequest(DownFileHash, memoryStream);
			}
			if (requestSources)
			{
				memoryStream.Seek(0L, SeekOrigin.End);
				new CRequestSourceExchange(memoryStream, DownFileHash);
				if (connection != null)
				{
					m_LastSourcesRequest = DateTime.Now;
					m_DownloadElement.SourcesList.SetLastSourceExchangeRequest();
				}
			}
			if (connection != null)
			{
				connection.SendPacket(memoryStream);
			}
		}

		private bool m_AllowSourceExchangeRequest()
		{
			if (!m_EmuleProtocol || DownFileHash == null)
			{
				return false;
			}
			if (m_DownloadElement == null)
			{
				m_DownloadElement = CKernel.FilesList[DownFileHash];
			}
			if (m_DownloadElement == null || m_DownloadElement.SourcesList == null)
			{
				return false;
			}
			long num = ((DateTime.Now.Ticks - m_DownloadElement.Statistics.StartTime.Ticks >= 1200000000) ? 2000000000 : 200000000);
			if (DateTime.Now.Ticks - m_LastSourcesRequest.Ticks > 12000000000L && DateTime.Now.Ticks - m_DownloadElement.SourcesList.GetLastSourceExchangeRequest().Ticks > num && m_SourceExchangeVersion >= 1 && CKernel.Preferences.GetBool("UseEmuleProtocol"))
			{
				return m_DownloadElement.File.MaxSources > m_DownloadElement.SourcesList.Count() - 5;
			}
			return false;
		}

		private void m_PublishWebCacheBlock(uint start, uint end)
		{
			if (DownloadElement == null || DownloadElement.SourcesList == null)
			{
				return;
			}
			uint chunkNumberAt = CHash.GetChunkNumberAt(start);
			try
			{
				lock (DownloadElement.SourcesList.SyncRoot())
				{
					foreach (CClient sources in DownloadElement.SourcesList)
					{
						if (sources != this && sources.DownloadElement == DownloadElement && sources.WebCacheName == CKernel.WebCache.Name && sources.DownFileChunks != null && sources.DownFileChunks.Length >= chunkNumberAt && sources.DownFileChunks[chunkNumberAt] == 0 && sources.UDPPort > 0 && sources.UserID > 16777216)
						{
							MemoryStream memoryStream = new MemoryStream();
							new CCmdCachedBlock(sources.WebCacheDownloadId, CKernel.WebCache.IP, m_ID, m_Port, DownFileHash, start, end, m_ARC4Encoder.LastKey, memoryStream);
							IPEndPoint remoteHost = new IPEndPoint(sources.UserID, sources.UDPPort);
							CKernel.UDPListener.SendPacketUDP(memoryStream.GetBuffer(), remoteHost);
						}
					}
				}
				CLog.Log(Constants.Log.Verbose, "Cache Downloaded block published");
			}
			catch
			{
				CLog.Log(Constants.Log.Verbose, "Error publishing cached blocks");
			}
		}

		private void m_ProcessReceivedBlock(CReceivedBlock receivedBlock)
		{
			int num = 0;
			CKernel.GlobalStatistics.IncSessionDown(receivedBlock.Data.Length);
			lock (m_DownloadBlocks)
			{
				while (num < m_DownloadBlocks.Count)
				{
					CFileBlock cFileBlock = (CFileBlock)m_DownloadBlocks[num];
					if (cFileBlock.start <= receivedBlock.Start && cFileBlock.end + 1 >= receivedBlock.End)
					{
						if (!CKernel.SameHash(ref cFileBlock.FileHash, ref receivedBlock.FileHash))
						{
							continue;
						}
						if (cFileBlock.buffer == null)
						{
							cFileBlock.buffer = new byte[cFileBlock.end + 1 - cFileBlock.start];
						}
						cFileBlock.position = receivedBlock.End;
						Buffer.BlockCopy(receivedBlock.Data, 0, cFileBlock.buffer, (int)(receivedBlock.Start - cFileBlock.start), (int)(receivedBlock.End - receivedBlock.Start));
						if (cFileBlock.end + 1 != receivedBlock.End)
						{
							break;
						}
						receivedBlock.Data = null;
						receivedBlock = null;
						CElement cElement = CKernel.FilesList[cFileBlock.FileHash];
						if (cElement != m_DownloadElement)
						{
							m_DownloadElement = cElement;
							DownFileHash = (byte[])cFileBlock.FileHash.Clone();
						}
						if (m_DownloadElement != null)
						{
							if (!m_DownloadElement.File.WriteBlock(cFileBlock.start, cFileBlock.end, cFileBlock.buffer))
							{
								m_DownloadElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
								CKernel.FilesList.StopFile(m_DownloadElement.File.FileHash);
							}
							if (m_DownloadElement != null)
							{
								m_DownloadElement.Statistics.IncSessionDownload(cFileBlock.end - cFileBlock.start + 1);
							}
							cFileBlock.buffer = null;
							if (IsDownloadingFromWebCache)
							{
								m_PublishWebCacheBlock(cFileBlock.start, cFileBlock.end);
							}
							cFileBlock = null;
						}
						if (m_DownloadBlocks.Count > 0)
						{
							m_DownloadBlocks.RemoveAt(num);
						}
						if (m_DownloadBlocks.Count < 4 && m_DownloadState == Protocol.DownloadState.Downloading && m_DownloadElement.File.FileStatus == Protocol.FileState.Ready)
						{
							if (IsDownloadingFromWebCache)
							{
								m_WebCacheDownErrors = 0;
								m_RequestBlocksWebCache(-1);
							}
							else
							{
								m_RequestBlocks();
							}
						}
						break;
					}
					num++;
				}
			}
		}

		private void m_ProcessCompressedBlock(CReceivedCompressedBlock receivedBlock)
		{
			int num = 0;
			CKernel.GlobalStatistics.IncSessionDown(receivedBlock.Data.Length);
			lock (m_DownloadBlocks)
			{
				while (num < m_DownloadBlocks.Count)
				{
					CFileBlock cFileBlock = (CFileBlock)m_DownloadBlocks[num];
					if (cFileBlock.start == receivedBlock.Start)
					{
						if (!CKernel.SameHash(ref cFileBlock.FileHash, ref receivedBlock.FileHash))
						{
							continue;
						}
						if (cFileBlock.buffer == null)
						{
							cFileBlock.buffer = new byte[cFileBlock.end + 1 - cFileBlock.start];
						}
						cFileBlock.compressed = true;
						Buffer.BlockCopy(receivedBlock.Data, 0, cFileBlock.buffer, (int)(cFileBlock.position - cFileBlock.start), receivedBlock.Data.Length);
						m_DownloadedBytes += (uint)receivedBlock.Data.Length;
						cFileBlock.position += (uint)receivedBlock.Data.Length;
						if (cFileBlock.position != receivedBlock.End)
						{
							break;
						}
						receivedBlock.Data = null;
						receivedBlock = null;
						int num2 = CReceivedCompressedBlock.Uncompress(ref cFileBlock.buffer);
						if (num2 == cFileBlock.end - cFileBlock.start + 1)
						{
							CElement cElement = CKernel.FilesList[cFileBlock.FileHash];
							if (cElement != m_DownloadElement)
							{
								m_DownloadElement = cElement;
								DownFileHash = (byte[])cFileBlock.FileHash.Clone();
							}
							if (m_DownloadElement != null)
							{
								if (!m_DownloadElement.File.WriteBlock(cFileBlock.start, (uint)((int)cFileBlock.start + cFileBlock.buffer.Length - 1), cFileBlock.buffer))
								{
									m_DownloadElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
									CKernel.FilesList.StopFile(m_DownloadElement.File.FileHash);
								}
								if (m_DownloadElement != null)
								{
									m_DownloadElement.Statistics.IncSessionDownload(cFileBlock.end - cFileBlock.start + 1);
								}
							}
						}
						else
						{
							m_DownloadElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
						}
						cFileBlock.buffer = null;
						cFileBlock = null;
						if (m_DownloadBlocks.Count > 0)
						{
							m_DownloadBlocks.RemoveAt(num);
						}
						if (m_DownloadBlocks.Count < 4 && m_DownloadState == Protocol.DownloadState.Downloading)
						{
							m_RequestBlocks();
						}
						break;
					}
					num++;
				}
			}
		}

		private void m_SendQREmule(ushort QR)
		{
			MemoryStream buffer = new MemoryStream();
			new CMuleQR(buffer, QR);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
		}

		public void ProcessCrumbSetResponse(byte[] packet)
		{
			if (m_DownloadElement.File.HashSetNeeded() || m_DownloadElement.File.CrumbsHashSetNeeded())
			{
				CLog.Log(Constants.Log.Verbose, m_UserName + " Len:" + packet.Length + " CrumbSetResponse: " + m_DownloadElement.File.FileName);
				new CCrumbSetResponse(new MemoryStream(packet), ref m_DownloadElement.File);
			}
			if (!m_DownloadElement.File.CrumbsHashSetNeeded())
			{
				TryDownload();
			}
		}

		private void CancelDownloadTransfer(bool cleaningFromsourcesList)
		{
			MemoryStream buffer = new MemoryStream();
			new CCancelTransfer(buffer);
			if (connection != null)
			{
				connection.SendPacket(buffer);
			}
			m_CleanDownloadBlocks();
			m_DownloadSpeeds.Clear();
			m_DownloadSpeed = 0f;
			m_DownloadState = Protocol.DownloadState.None;
			if (m_OtherDownFiles != null && m_OtherDownFiles.Count > 0 && !cleaningFromsourcesList)
			{
				m_DownloadElement.SourcesList.RemoveSource(this);
			}
		}

		protected void m_CleanDownloadBlocks()
		{
			m_DownloadedBytesAcumul += m_DownloadedBytes;
			m_DownloadBytesLastSecond = 0u;
			m_DownloadedBytes = 0u;
			while (m_DownloadBlocks.Count > 0)
			{
				CFileBlock cFileBlock = (CFileBlock)m_DownloadBlocks[0];
				m_DownloadBlocks.RemoveAt(0);
				CElement cElement = CKernel.FilesList[cFileBlock.FileHash];
				if (cElement == null)
				{
					continue;
				}
				if (cFileBlock.position != cFileBlock.start)
				{
					if (!cFileBlock.compressed && cFileBlock.position > 1)
					{
						if (!cElement.File.WriteBlock(cFileBlock.start, cFileBlock.position - 1, cFileBlock.buffer))
						{
							cElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
							CKernel.FilesList.StopFile(cElement.File.FileHash);
						}
					}
					else
					{
						cElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
					}
				}
				else
				{
					cElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
				}
				cFileBlock = null;
			}
		}

		private void m_OnConnetionReady()
		{
			m_ConexionTries = 0;
			if (m_UploadState == Protocol.UploadState.Connecting || m_UploadState == Protocol.UploadState.WaitCallBack)
			{
				m_UploadState = Protocol.UploadState.Uploading;
				StartUpload();
			}
			if (m_DownloadState == Protocol.DownloadState.Connecting)
			{
				m_DownloadState = Protocol.DownloadState.Connected;
				TryDownload();
			}
			if (m_DownloadState == Protocol.DownloadState.WaitCallBack)
			{
				m_DownloadState = Protocol.DownloadState.Connected;
				TryDownload();
			}
			if (m_SharedFilesRequested)
			{
				RequestSharedList();
			}
			if (m_ChatMessages != null && m_ChatMessages.Count > 0)
			{
				SendChatMessage("");
			}
		}

		private bool m_ShouldAllowNewWebCacheBlock()
		{
			TimeSpan timeSpan = DateTime.Now - m_StartUploadTransferTime;
			if (!m_IsPartner && (m_UploadedBytes > 9728000 || timeSpan.Duration() > new TimeSpan(0, 45, 0)) && CKernel.Queue.Count > 0)
			{
				CancelUploadTransfer(enqueue: true);
				return false;
			}
			return true;
		}

		private bool m_ShouldCancelUpload()
		{
			TimeSpan timeSpan = DateTime.Now - m_StartUploadTransferTime;
			if (connection == null || !connection.Connected)
			{
				return true;
			}
			if (IsUploadingToWebCache)
			{
				return false;
			}
			if (!m_IsPartner && (m_UploadedBytes > 9728000 || timeSpan.Duration() > new TimeSpan(0, 45, 0)) && CKernel.Queue.Count > 0)
			{
				CancelUploadTransfer(enqueue: true);
				return true;
			}
			if (m_IsPartner && DateTime.Now - m_PartnerStartedTime > new TimeSpan(0, 1, 0))
			{
				if (DownloadSpeed / 1024f < UploadSpeed / 3f)
				{
					if (m_TimesPartnerSlow > 3 || m_DownloadState != Protocol.DownloadState.Downloading)
					{
						m_BadPartnerTime = DateTime.Now;
						m_TimesPartnerSlow = 0;
						CLog.Log(Constants.Log.Verbose, "Removed Bad partner" + UserName + " Do: " + DownloadSpeed + " UP: " + UploadSpeed);
						CancelUploadTransfer(enqueue: true);
						return true;
					}
					m_PartnerStartedTime = DateTime.Now;
					m_TimesPartnerSlow++;
				}
				else
				{
					if (DownloadSpeed / 1024f > UploadSpeed && m_TimesPartnerSlow > 0)
					{
						m_TimesPartnerSlow--;
					}
					m_PartnerStartedTime = DateTime.Now + new TimeSpan(0, 2, 0);
				}
			}
			return false;
		}

		private bool m_CreateDataPackets()
		{
			if (IsUploadingToWebCache)
			{
				return m_CreateWebCacheDataPackets();
			}
			return m_CreateEdonketDataPackets();
		}

		private bool m_CreateEdonketDataPackets()
		{
			CFileBlock cFileBlock = (CFileBlock)m_UploadBlocks[0];
			byte[] array = null;
			CElement cElement = (m_UploadElement = CKernel.FilesList[cFileBlock.FileHash]);
			if (CKernel.SameHash(ref m_UpFileHash, ref cFileBlock.FileHash))
			{
				Buffer.BlockCopy(cFileBlock.FileHash, 0, m_UpFileHash, 0, 16);
			}
			if (cElement != null && cFileBlock.end - cFileBlock.start < 185000)
			{
				array = cElement.File.ReadBlock(cFileBlock.start, cFileBlock.end - 1, esCorrupto: false);
			}
			if (array == null || cElement == null)
			{
				CancelUploadTransfer(enqueue: false);
				return false;
			}
			MemoryStream data = new MemoryStream(array);
			new CSendBlock(data, cFileBlock.start, cFileBlock.end, cFileBlock.FileHash, ref m_UploadDataPackets);
			array = null;
			m_UploadBlocks.Remove(cFileBlock);
			m_SendingBlock = cFileBlock;
			return true;
		}

		private bool m_CreateWebCacheDataPackets()
		{
			CFileBlock cFileBlock = (CFileBlock)m_UploadBlocks[0];
			m_UploadBlocks.Remove(cFileBlock);
			byte[] array = null;
			CElement cElement = (m_UploadElement = CKernel.FilesList[cFileBlock.FileHash]);
			if (CKernel.SameHash(ref m_UpFileHash, ref cFileBlock.FileHash))
			{
				Buffer.BlockCopy(cFileBlock.FileHash, 0, m_UpFileHash, 0, 16);
			}
			if (cElement != null && cFileBlock.end - cFileBlock.start < 185000)
			{
				array = cElement.File.ReadBlock(cFileBlock.start, cFileBlock.end, esCorrupto: false);
			}
			if (array == null || cElement == null)
			{
				CancelUploadTransfer(enqueue: false);
				return false;
			}
			byte[] array2 = m_ARC4Decoder.Decript(array);
			string text = "HTTP/1.1 200\r\n";
			text = text + "Content-Length: " + array.Length + "\r\n";
			text += "Cache-Control: public\r\n";
			text += "Expires: Mon, 31 Oct 2007 02:09:07 GMT\r\n";
			text += "Connection: keep-alive\r\nProxy-Connection: keep-alive\r\n";
			object obj = text;
			text = string.Concat(obj, "Server: lphant", 2u.ToString(), ".", 8u, "\r\n");
			text += "\r\n";
			MemoryStream memoryStream = new MemoryStream();
			byte[] bytes = Encoding.Default.GetBytes(text);
			memoryStream.Write(bytes, 0, bytes.Length);
			memoryStream.Write(array2, 0, array2.Length);
			memoryStream.Seek(0L, SeekOrigin.Begin);
			BinaryReader binaryReader = new BinaryReader(memoryStream);
			uint num = cFileBlock.start;
			uint num2 = (uint)((int)cFileBlock.end + bytes.Length + 1);
			while (num != num2)
			{
				MemoryStream memoryStream2 = new MemoryStream();
				BinaryWriter binaryWriter = new BinaryWriter(memoryStream2);
				uint num3 = ((num2 - num <= 10240) ? (num2 - num) : 10240u);
				binaryWriter.Write(binaryReader.ReadBytes((int)num3));
				num += num3;
				m_UploadDataPackets.Add(memoryStream2);
				binaryWriter = null;
				memoryStream2 = null;
			}
			binaryReader.Close();
			memoryStream.Close();
			array = null;
			binaryReader = null;
			return true;
		}

		private bool m_SendCachedBlocks()
		{
			if (m_CachedBlocksSent)
			{
				return false;
			}
			if (m_UpFileHash == null)
			{
				return false;
			}
			MemoryStream buffer = new MemoryStream();
			CCCmdCachedMultiBlockFile cCCmdCachedMultiBlockFile = new CCCmdCachedMultiBlockFile(CKernel.WebCache.SucceddBlocks, CKernel.WebCache.IP, m_UpFileHash, m_UpFileChunks, buffer);
			if (cCCmdCachedMultiBlockFile.n > 0)
			{
				if (connection != null)
				{
					connection.SendPacket(buffer);
				}
				return true;
			}
			return false;
		}

		public void ProcessCachedBlocks(byte[] packet)
		{
			CCCmdCachedMultiBlockFile cCCmdCachedMultiBlockFile = new CCCmdCachedMultiBlockFile(new MemoryStream(packet));
			if (cCCmdCachedMultiBlockFile.n <= 0)
			{
				return;
			}
			foreach (CCmdCachedBlock block in cCCmdCachedMultiBlockFile.Blocks)
			{
				CKernel.WebCache.AddCachedBlock(block, this);
			}
		}

		public bool CanCloseConnection()
		{
			if (m_Software == 0 && m_DownloadState == Protocol.DownloadState.OnQueue && !IsUploadingToWebCache && !IsDownloadingFromWebCache && (m_UploadState == Protocol.UploadState.OnQueue || m_UploadState == Protocol.UploadState.None))
			{
				return true;
			}
			return false;
		}
	}
	internal class CClientsList
	{
		private DateTime m_LastConnection;

		private ArrayList m_List;

		public CClientsList()
		{
			m_List = ArrayList.Synchronized(new ArrayList());
			m_LastConnection = DateTime.MinValue;
		}

		public CClient GetClient(uint ID, ushort port, uint serverIP, byte[] ClientHash)
		{
			return CKernel.GetClient(m_List, ID, port, serverIP, ClientHash);
		}

		public CClient GetClient(uint IP, ushort UDPPort)
		{
			lock (m_List.SyncRoot)
			{
				foreach (CClient item in m_List)
				{
					if (item.UserID == IP && item.UDPPort == UDPPort)
					{
						return item;
					}
				}
			}
			return null;
		}

		public CClient GetClientByWebCacheUpId(uint id)
		{
			lock (m_List.SyncRoot)
			{
				foreach (CClient item in m_List)
				{
					if (item.WebCacheUploadId == id)
					{
						return item;
					}
				}
			}
			return null;
		}

		public bool AddClient(CClient Client)
		{
			CClient client = GetClient(Client.UserID, Client.Port, Client.ServerIP, Client.UserHash);
			if (client == null)
			{
				m_List.Add(Client);
				return true;
			}
			return false;
		}

		public CClient AddClient(uint IP, ushort port, uint ServerIP, byte[] HashClient, ushort ServerPort, byte[] FileHashDescarga)
		{
			return AddClient(IP, port, ServerIP, HashClient, ServerPort, FileHashDescarga, Constants.FriendLevel.NoFriend);
		}

		public CClient AddClient(uint IP, ushort port, uint ServerIP, byte[] HashClient, ushort ServerPort, byte[] FileHashDescarga, Constants.FriendLevel friendLevel)
		{
			CClient cClient = GetClient(IP, port, ServerIP, HashClient);
			if (cClient == null)
			{
				cClient = new CClient(port, IP, ServerIP, ServerPort, FileHashDescarga);
				cClient.FriendStatus = friendLevel;
				if (m_LastConnection < DateTime.Now - new TimeSpan(0, 21, 0))
				{
					m_LastConnection = DateTime.Now - new TimeSpan(0, 0, 20, 59, 700);
					cClient.LastDownloadRequest = DateTime.Now - new TimeSpan(0, 21, 0);
				}
				else
				{
					m_LastConnection += new TimeSpan(0, 0, 0, 0, 300);
					cClient.LastDownloadRequest = m_LastConnection;
				}
				m_List.Add(cClient);
			}
			else if (!cClient.IsFriend)
			{
				cClient.FriendStatus = friendLevel;
			}
			else
			{
				CKernel.FriendsList.Add(IP, port, ServerIP, HashClient, ServerPort, "", cClient.UserName, cClient.Software, cClient.Version);
			}
			return cClient;
		}

		public void AddClientToFile(CClient client, byte[] FileHash)
		{
			if (client.DownFileHash == null)
			{
				client.DownFileHash = FileHash;
				CKernel.FilesList.AddSource(FileHash, ref client);
			}
			else if (CKernel.SameHash(ref FileHash, ref client.DownFileHash))
			{
				CKernel.FilesList.AddSource(FileHash, ref client);
			}
			else
			{
				client.AddOtherDownloadFile(CKernel.HashToString(FileHash));
			}
		}

		public CClient AddClientToFile(uint IP, ushort port, uint serverIP, ushort serverPort, byte[] FileHash)
		{
			if (CKernel.IPFilter != null && CKernel.IPFilter.BlockIP(IP))
			{
				CLog.Log(Constants.Log.Verbose, "IP_BLOCKED", new IPAddress(IP).ToString(), CKernel.IPFilter.BlockedIPDescription);
				return null;
			}
			CClient cClient = AddClient(IP, port, serverIP, null, serverPort, FileHash);
			AddClientToFile(cClient, FileHash);
			return cClient;
		}

		public void AddClientsToFile(stDatosFuente[] sources, byte[] FileHash)
		{
			for (int i = 0; i < sources.Length; i++)
			{
				stDatosFuente stDatosFuente2 = sources[i];
				AddClientToFile(stDatosFuente2.IP, stDatosFuente2.Port, stDatosFuente2.ServerIP, stDatosFuente2.ServerPort, FileHash);
			}
		}

		public void IsClientNeeded(CClient client)
		{
			if ((client.DownFileHash == null || (client.DownFileHash != null && CKernel.FilesList[client.DownFileHash] == null) || (client.DownFileHash != null && CKernel.FilesList[client.DownFileHash].SourcesList == null) || (client.DownFileHash != null && CKernel.FilesList[client.DownFileHash].SourcesList != null && !CKernel.FilesList[client.DownFileHash].SourcesList.Contains(client))) && !client.DownloadVariousFiles && !CKernel.Queue.ContainsClient(client) && (client.connection == null || !client.connection.Connected) && !client.IsFriend)
			{
				m_List.Remove(client);
			}
		}

		public void SwapClientsToHigherPriorityFile()
		{
			lock (m_List.SyncRoot)
			{
				for (int i = 0; i < m_List.Count; i++)
				{
					try
					{
						CClient cClient = (CClient)m_List[i];
						cClient.SwapToHigherPriorityFile();
					}
					catch
					{
					}
				}
			}
		}
	}
	internal class DonkeyHeader
	{
		public Protocol.ProtocolType eDonkeyID;

		public uint Packetlength;

		public byte Command;

		public DonkeyHeader(byte command)
		{
			eDonkeyID = Protocol.ProtocolType.eDonkey;
			Command = command;
			Packetlength = 6u;
		}

		public DonkeyHeader(byte command, Protocol.ProtocolType protocol)
		{
			eDonkeyID = protocol;
			Command = command;
			Packetlength = 6u;
		}

		public DonkeyHeader(byte command, BinaryWriter writer)
		{
			eDonkeyID = Protocol.ProtocolType.eDonkey;
			Command = command;
			Packetlength = 6u;
			Serialize(writer);
		}

		public DonkeyHeader(byte command, BinaryWriter writer, Protocol.ProtocolType protocol)
		{
			eDonkeyID = protocol;
			Command = command;
			Packetlength = 6u;
			Serialize(writer);
		}

		public DonkeyHeader(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			eDonkeyID = (Protocol.ProtocolType)binaryReader.ReadByte();
			Packetlength = (uint)binaryReader.ReadInt32();
			Command = binaryReader.ReadByte();
		}

		public void Serialize(BinaryWriter writer)
		{
			writer.Write((byte)eDonkeyID);
			writer.Write(Packetlength);
			writer.Write(Command);
		}
	}
	internal class CParameterReader
	{
		public byte type;

		public byte id;

		public string nombreParam;

		public string valorString;

		public uint valorNum;

		public CParameterReader(BinaryReader reader)
		{
			type = reader.ReadByte();
			ushort num = reader.ReadUInt16();
			if (num == 1)
			{
				id = reader.ReadByte();
			}
			else if (num > 0)
			{
				nombreParam = new string(reader.ReadChars(num));
			}
			if (type == 2)
			{
				num = reader.ReadUInt16();
				byte[] bytes = reader.ReadBytes(num);
				UTF8Encoding uTF8Encoding = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);
				try
				{
					valorString = uTF8Encoding.GetString(bytes);
					return;
				}
				catch
				{
					valorString = Encoding.Default.GetString(bytes);
					return;
				}
			}
			if (type == 3)
			{
				valorNum = reader.ReadUInt32();
			}
			else if (type == 4)
			{
				reader.ReadBytes(4);
			}
			else if (type == 1)
			{
				reader.ReadBytes(16);
			}
			else if (type == 5)
			{
				reader.ReadByte();
			}
		}
	}
	internal class CParametersSaver
	{
		public CParametersSaver(byte type, byte id, string name, string valueString, uint valueNum, BinaryWriter writer)
		{
			switch (type)
			{
			case 2:
				if (name != null)
				{
					new ParameterWriter(name, valueString, writer);
				}
				else
				{
					new ParameterWriter(id, valueString, writer);
				}
				break;
			case 3:
				if (name != null)
				{
					new ParameterWriter(name, valueNum, writer);
				}
				else
				{
					new ParameterWriter(id, valueNum, writer);
				}
				break;
			}
		}
	}
	internal struct ParameterWriter
	{
		private const short typeParameter = 1;

		private byte m_type;

		private object m_id;

		private object m_value;

		public ParameterWriter(byte id, uint value, BinaryWriter writer)
		{
			m_type = 3;
			m_id = id;
			m_value = value;
			Serialize(writer);
		}

		public ParameterWriter(byte id, uint value)
		{
			m_type = 3;
			m_id = id;
			m_value = value;
		}

		public ParameterWriter(byte id, string value, BinaryWriter writer)
		{
			m_type = 2;
			m_id = id;
			m_value = value;
			Serialize(writer);
		}

		public ParameterWriter(byte id, string value)
		{
			m_type = 2;
			m_id = id;
			m_value = value;
		}

		public ParameterWriter(string id, uint value, BinaryWriter writer)
		{
			m_type = 3;
			m_id = id;
			m_value = value;
			Serialize(writer);
		}

		public ParameterWriter(string id, uint value)
		{
			m_type = 3;
			m_id = id;
			m_value = value;
		}

		public ParameterWriter(string id, string value, BinaryWriter writer)
		{
			m_type = 2;
			m_id = id;
			m_value = value;
			Serialize(writer);
		}

		public ParameterWriter(string id, string value)
		{
			m_type = 2;
			m_id = id;
			m_value = value;
		}

		public void Serialize(BinaryWriter writer)
		{
			if (m_id is string)
			{
				SerializeString(writer);
			}
			else
			{
				SerializeNumeric(writer);
			}
		}

		internal void SerializeNumeric(BinaryWriter writer)
		{
			byte value = (byte)m_id;
			writer.Write(m_type);
			writer.Write((short)1);
			writer.Write(value);
			if (m_value is string)
			{
				string s = (string)m_value;
				byte[] bytes = Encoding.UTF8.GetBytes(s);
				writer.Write((ushort)bytes.Length);
				writer.Write(bytes);
			}
			else
			{
				uint value2 = (uint)m_value;
				writer.Write(value2);
			}
		}

		internal void SerializeString(BinaryWriter writer)
		{
			string text = (string)m_id;
			writer.Write(m_type);
			writer.Write((ushort)text.ToCharArray().Length);
			writer.Write(text.ToCharArray());
			if (m_value is string)
			{
				string s = (string)m_value;
				byte[] bytes = Encoding.UTF8.GetBytes(s);
				writer.Write((ushort)bytes.Length);
				writer.Write(bytes);
			}
			else
			{
				uint value = (uint)m_value;
				writer.Write(value);
			}
		}
	}
	public struct CReceiveHello
	{
		public byte HashSize;

		public byte[] Hash;

		public uint UserID;

		public ushort UserPort;

		public string UserName;

		public uint Version;

		public uint ServerIP;

		public ushort ServerPort;

		public byte software;

		public string ModVersion;

		public uint VersioneMuleMajor;

		public uint VersioneMuleMinor;

		public uint VersioneMuleRevision;

		public byte VersionCompression;

		public byte VersionSourceExchange;

		public byte VersionUDP;

		public byte VersionComments;

		public byte VersionExtendedRequests;

		public uint VersionLphant;

		public uint IDClientCompatible;

		public bool AllowViewSharedFiles;

		public ushort PortUDP;

		public bool ExtendedInfoComplete;

		public bool SupportsHorde;

		public bool SupportsMultipacket;

		public bool SupportsWebCache;

		public uint WebCacheFlags;

		public CReceiveHello(bool bRespuesta, MemoryStream buffer)
		{
			int num = 0;
			AllowViewSharedFiles = true;
			IDClientCompatible = 0u;
			VersionUDP = 0;
			VersionComments = 0;
			VersionCompression = 0;
			VersioneMuleMinor = 0u;
			VersioneMuleRevision = 0u;
			VersioneMuleMajor = 0u;
			VersionExtendedRequests = 0;
			VersionLphant = 0u;
			VersionSourceExchange = 0;
			PortUDP = 0;
			SupportsHorde = false;
			SupportsMultipacket = false;
			SupportsWebCache = false;
			WebCacheFlags = 0u;
			BinaryReader binaryReader = new BinaryReader(buffer);
			ExtendedInfoComplete = false;
			if (bRespuesta)
			{
				HashSize = 16;
			}
			else
			{
				HashSize = binaryReader.ReadByte();
			}
			Hash = binaryReader.ReadBytes(HashSize);
			software = 51;
			if (Hash[5] == 14 && Hash[14] == 111)
			{
				software = 0;
			}
			UserID = binaryReader.ReadUInt32();
			UserPort = binaryReader.ReadUInt16();
			uint num2 = binaryReader.ReadUInt32();
			UserName = "";
			Version = 0u;
			ModVersion = "";
			for (int i = 0; i != num2; i++)
			{
				CParameterReader cParameterReader = new CParameterReader(binaryReader);
				switch ((Protocol.ClientParameter)cParameterReader.id)
				{
				case Protocol.ClientParameter.Name:
					UserName = cParameterReader.valorString;
					break;
				case Protocol.ClientParameter.Version:
					Version = cParameterReader.valorNum;
					break;
				case Protocol.ClientParameter.ModVersion:
					ModVersion = cParameterReader.valorString;
					break;
				case Protocol.ClientParameter.Port:
					UserPort = (ushort)cParameterReader.valorNum;
					break;
				case Protocol.ClientParameter.EmuleVersion:
					VersioneMuleMajor = ((cParameterReader.valorNum & 0xFFFFFF) >> 17) & 0x7F;
					VersioneMuleMinor = ((cParameterReader.valorNum & 0xFFFFFF) >> 10) & 0x7F;
					VersioneMuleRevision = ((cParameterReader.valorNum & 0xFFFFFF) >> 7) & 7;
					IDClientCompatible = cParameterReader.valorNum >> 24;
					num |= 4;
					break;
				case Protocol.ClientParameter.EmuleUDPPort:
					PortUDP = (ushort)cParameterReader.valorNum;
					num |= 1;
					break;
				case Protocol.ClientParameter.Emule_MiscOptions1:
					VersionUDP = (byte)((cParameterReader.valorNum >> 24) & 0xF);
					VersionCompression = (byte)((cParameterReader.valorNum >> 20) & 0xF);
					VersionSourceExchange = (byte)((cParameterReader.valorNum >> 12) & 0xF);
					VersionExtendedRequests = (byte)((cParameterReader.valorNum >> 8) & 0xF);
					VersionComments = (byte)((cParameterReader.valorNum >> 4) & 0xF);
					AllowViewSharedFiles = ((cParameterReader.valorNum >> 2) & 1) != 0;
					SupportsMultipacket = ((cParameterReader.valorNum >> 1) & 1) != 0;
					num |= 2;
					break;
				case Protocol.ClientParameter.WebCacheVersion:
					SupportsWebCache = true;
					break;
				case Protocol.ClientParameter.WebCacheFlags:
					if (SupportsWebCache)
					{
						WebCacheFlags = cParameterReader.valorNum;
					}
					break;
				default:
					if (cParameterReader.id == 0 && cParameterReader.nombreParam == "pr" && cParameterReader.valorNum == 1)
					{
						SupportsHorde = true;
					}
					break;
				}
			}
			ServerIP = binaryReader.ReadUInt32();
			ServerPort = binaryReader.ReadUInt16();
			if ((num & 4) == 4)
			{
				ExtendedInfoComplete = true;
			}
			if (buffer.Length - buffer.Position >= 3)
			{
				software = 50;
				uint num3 = binaryReader.ReadUInt32();
				if (num3 == 1262767181)
				{
					software = 10;
				}
			}
			if (IDClientCompatible == 20 && VersioneMuleMajor != 0)
			{
				VersioneMuleMajor--;
			}
			if (Version > 10000 && Version < 100000)
			{
				Version -= Version / 10000 * 10000;
			}
			if (Version > 1000)
			{
				Version -= Version / 1000 * 1000;
			}
			if (Version < 100)
			{
				Version *= 10u;
			}
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}
	}
	internal class CSendHello
	{
		public CSendHello(bool response, MemoryStream buffer, CServer server, bool wcInfoNeeded)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader;
			if (response)
			{
				donkeyHeader = new DonkeyHeader(76, binaryWriter);
			}
			else
			{
				donkeyHeader = new DonkeyHeader(1, binaryWriter);
				binaryWriter.Write((byte)CKernel.Preferences.GetByteArray("UserHash").Length);
			}
			binaryWriter.Write(CKernel.Preferences.GetByteArray("UserHash"));
			binaryWriter.Write(CKernel.Preferences.GetUInt("ID"));
			binaryWriter.Write(CKernel.Preferences.GetUShort("TCPPort"));
			uint num = 5u;
			num += 2;
			binaryWriter.Write(num);
			string text = CKernel.Preferences.GetString("UserName");
			if (text.IndexOf("lphant") < 0)
			{
				text += " (Lphant.com)";
			}
			new ParameterWriter(1, text, binaryWriter);
			new ParameterWriter(17, 60u, binaryWriter);
			new ParameterWriter(251, 335814656u, binaryWriter);
			new ParameterWriter(249, CKernel.Preferences.GetUShort("UDPPort"), binaryWriter);
			new ParameterWriter(250, 0x14102110 | ((((Constants.AllowViewShared)CKernel.Preferences.GetEnum("AllowViewShared", Constants.AllowViewShared.Nobody) == Constants.AllowViewShared.Nobody) ? 1u : 0u) << 2) | 2, binaryWriter);
			new ParameterWriter(105, 1095910196u, binaryWriter);
			uint num2 = 2u;
			if (wcInfoNeeded)
			{
				num2++;
			}
			new ParameterWriter(106, num2, binaryWriter);
			if (server == null)
			{
				binaryWriter.Write(0u);
				binaryWriter.Write((ushort)0);
			}
			else
			{
				binaryWriter.Write(server.IP);
				binaryWriter.Write(server.MainPort);
			}
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CFileRequest
	{
		public byte[] FileHash;

		public byte[] Partes;

		public CFileRequest(MemoryStream buffer)
		{
			if (buffer.Length >= 16)
			{
				BinaryReader binaryReader = new BinaryReader(buffer);
				FileHash = binaryReader.ReadBytes(16);
				if (buffer.Length > 16)
				{
					Partes = ReadFileStatus(binaryReader);
				}
				binaryReader.Close();
				buffer.Close();
				buffer = null;
			}
		}

		public CFileRequest(byte[] Hash, byte[] Partes, MemoryStream buffer)
		{
			uint num = (uint)buffer.Position;
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(88, binaryWriter);
			binaryWriter.Write(Hash, 0, 16);
			WriteFileStatus(Partes, binaryWriter);
			donkeyHeader.Packetlength = (uint)((int)buffer.Position - (int)num - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}

		public static byte[] ReadFileStatus(BinaryReader reader)
		{
			byte[] array = null;
			ushort num = reader.ReadUInt16();
			if (num > 0)
			{
				array = new byte[num];
				short num2 = 0;
				while (num2 != num)
				{
					byte b = reader.ReadByte();
					short num3 = 0;
					do
					{
						array[num2] = (byte)((((b >> (int)num3) & 1) == 1) ? 3 : 0);
						num2++;
						num3++;
					}
					while (num3 != 8 && num2 != num);
				}
			}
			return array;
		}

		public static void WriteFileStatus(byte[] Partes, BinaryWriter writer)
		{
			if (Partes == null || Partes.Length <= 0)
			{
				return;
			}
			ushort num = (ushort)Partes.Length;
			writer.Write(num);
			if (num <= 0)
			{
				return;
			}
			short num2 = 0;
			while (num2 != num)
			{
				byte b = 0;
				short num3 = 0;
				do
				{
					if (Partes[num2] == 3)
					{
						b |= (byte)(1 << (int)num3);
					}
					num3++;
					num2++;
				}
				while (num3 != 8 && num2 != num);
				writer.Write(b);
			}
		}
	}
	internal class CIDFileChange
	{
		public byte[] FileHash;

		public CIDFileChange(MemoryStream buffer)
		{
			if (buffer.Length == 16)
			{
				FileHash = new byte[16];
				buffer.Read(FileHash, 0, 16);
				buffer.Close();
				buffer = null;
			}
		}

		public CIDFileChange(byte[] Hash, MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(79);
			donkeyHeader.Packetlength = 17u;
			donkeyHeader.Serialize(binaryWriter);
			binaryWriter.Write(Hash, 0, 16);
		}
	}
	internal class CFileInfo
	{
		public byte[] FileHash;

		public string ClientFileName;

		public CFileInfo(MemoryStream buffer, bool ignoreHash)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			if (!ignoreHash)
			{
				FileHash = binaryReader.ReadBytes(16);
			}
			ushort count = binaryReader.ReadUInt16();
			byte[] bytes = binaryReader.ReadBytes(count);
			UTF8Encoding uTF8Encoding = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);
			try
			{
				ClientFileName = uTF8Encoding.GetString(bytes);
			}
			catch
			{
				ClientFileName = Encoding.Default.GetString(bytes);
			}
		}

		public CFileInfo(byte[] in_FileHash, string ClientFileName, MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(89, binaryWriter);
			binaryWriter.Write(in_FileHash, 0, 16);
			byte[] bytes = Encoding.UTF8.GetBytes(ClientFileName);
			binaryWriter.Write((ushort)bytes.Length);
			binaryWriter.Write(bytes);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CFileStatus
	{
		public byte[] FileHash;

		public ushort nChunks;

		public byte[] Chunks;

		public CFileStatus(MemoryStream buffer, bool readHash)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			if (readHash)
			{
				FileHash = binaryReader.ReadBytes(16);
			}
			if (binaryReader.PeekChar() == -1)
			{
				nChunks = 0;
			}
			else
			{
				nChunks = binaryReader.ReadUInt16();
			}
			if (nChunks <= 0)
			{
				return;
			}
			Chunks = new byte[nChunks];
			short num = 0;
			while (num != nChunks)
			{
				byte b = binaryReader.ReadByte();
				short num2 = 0;
				do
				{
					Chunks[num] = (byte)((((b >> (int)num2) & 1) == 1) ? 3 : 0);
					num++;
					num2++;
				}
				while ((num2 != 8) & (num != nChunks));
			}
		}

		public CFileStatus(byte[] in_FileHash, byte[] in_Partes, MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(80, binaryWriter);
			binaryWriter.Write(in_FileHash, 0, 16);
			WriteFileStatus(binaryWriter, in_Partes);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}

		public static void WriteFileStatus(BinaryWriter writer, byte[] in_Partes)
		{
			ushort num = (ushort)((in_Partes != null && in_Partes.Length != 0) ? ((ushort)in_Partes.Length) : 0);
			writer.Write(num);
			if (num <= 0)
			{
				return;
			}
			short num2 = 0;
			while (num2 != num)
			{
				byte b = 0;
				short num3 = 0;
				do
				{
					if (in_Partes[num2] == 3)
					{
						b |= (byte)(1 << (int)num3);
					}
					num3++;
					num2++;
				}
				while (num3 != 8 && num2 != num);
				writer.Write(b);
			}
		}
	}
	internal class CHashSetRequest
	{
		public CHashSetRequest(byte[] in_FileHash, MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(81, binaryWriter);
			binaryWriter.Write(in_FileHash, 0, 16);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CHashSetResponse
	{
		public CHashSetResponse(MemoryStream buffer, CFile File)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(82, binaryWriter);
			binaryWriter.Write(File.FileHash);
			binaryWriter.Write((ushort)File.HashSet.Count);
			foreach (byte[] item in File.HashSet)
			{
				binaryWriter.Write(item);
			}
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}

		public CHashSetResponse(MemoryStream buffer, ref CFile File)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			byte[] Hash = binaryReader.ReadBytes(16);
			if (!CKernel.SameHash(ref Hash, ref File.FileHash))
			{
				return;
			}
			ArrayList arrayList = new ArrayList();
			ushort num = binaryReader.ReadUInt16();
			if (num == 0)
			{
				arrayList.Add(Hash);
				File.HashSet = arrayList;
			}
			else
			{
				while (num > 0)
				{
					byte[] value = binaryReader.ReadBytes(16);
					arrayList.Add(value);
					num--;
				}
				byte[] Hash2 = CHash.DoHashSetHash(arrayList);
				if (CKernel.SameHash(ref Hash2, ref File.FileHash))
				{
					File.HashSet = arrayList;
				}
			}
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}
	}
	internal class CStartDownload
	{
		public CStartDownload(MemoryStream buffer, byte[] in_FileHash)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(84, binaryWriter);
			if (in_FileHash != null)
			{
				binaryWriter.Write(in_FileHash, 0, 16);
			}
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CStartDownloadPartner
	{
		public CStartDownloadPartner(MemoryStream buffer, byte[] in_FileHash)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(32, binaryWriter, Protocol.ProtocolType.lphant);
			if (in_FileHash != null)
			{
				binaryWriter.Write(in_FileHash, 0, 16);
			}
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CCancelTransfer
	{
		public CCancelTransfer(MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(86, binaryWriter);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CIDClientChange
	{
		public uint NewID;

		public uint ServerID;

		public CIDClientChange(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			NewID = binaryReader.ReadUInt32();
			ServerID = binaryReader.ReadUInt32();
		}
	}
	internal class CSharedFiles
	{
		public CSharedFiles(MemoryStream buffer, CFilesList fileList)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(75, binaryWriter);
			binaryWriter.Write((uint)fileList.Count);
			lock (fileList)
			{
				foreach (CElement value in fileList.Values)
				{
					binaryWriter.Write(value.File.FileHash);
					binaryWriter.Write(0u);
					binaryWriter.Write((ushort)0);
					binaryWriter.Write(value.File.FileType);
					new ParameterWriter(1, value.File.FileName, binaryWriter);
					new ParameterWriter(2, value.File.FileSize, binaryWriter);
				}
			}
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CAskSharedFiles
	{
		public CAskSharedFiles(MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(74, binaryWriter);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CMuleHello
	{
		public byte VersioneMule;

		public byte VersionEmuleProtocol;

		public byte VersionCompression;

		public byte VersionSourceExchange;

		public byte VersionUDP;

		public byte VersionComments;

		public byte VersionExtendedRequests;

		public uint VersionLphant;

		public uint IDClientCompatible;

		public ushort PortUDP;

		public string ModVersion;

		public CMuleHello(MemoryStream buffer, bool isResponse)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = ((!isResponse) ? new DonkeyHeader(1, binaryWriter, Protocol.ProtocolType.eMule) : new DonkeyHeader(2, binaryWriter, Protocol.ProtocolType.eMule));
			binaryWriter.Write((byte)48);
			binaryWriter.Write((byte)1);
			uint value = 8u;
			binaryWriter.Write(value);
			new ParameterWriter(32, 1u, binaryWriter);
			new ParameterWriter(33, CKernel.Preferences.GetUShort("UDPPort"), binaryWriter);
			new ParameterWriter(34, 4u, binaryWriter);
			new ParameterWriter(35, 2u, binaryWriter);
			new ParameterWriter(36, 1u, binaryWriter);
			new ParameterWriter(37, 1u, binaryWriter);
			new ParameterWriter(38, 20u, binaryWriter);
			new ParameterWriter(153, 8u, binaryWriter);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}

		public CMuleHello(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			VersioneMule = binaryReader.ReadByte();
			if (VersioneMule == 43)
			{
				VersioneMule = 34;
			}
			VersionEmuleProtocol = binaryReader.ReadByte();
			if (VersionEmuleProtocol == 1)
			{
				if (VersioneMule < 37 && VersioneMule > 34)
				{
					VersionUDP = 1;
				}
				if (VersioneMule < 37 && VersioneMule > 33)
				{
					VersionSourceExchange = 1;
				}
				if (VersioneMule == 36)
				{
					VersionComments = 1;
				}
			}
			PortUDP = 0;
			VersionCompression = 0;
			VersionSourceExchange = 1;
			ModVersion = "";
			uint num = binaryReader.ReadUInt32();
			if (VersionEmuleProtocol != 1)
			{
				return;
			}
			for (int i = 0; i != num; i++)
			{
				CParameterReader cParameterReader = new CParameterReader(binaryReader);
				switch (cParameterReader.id)
				{
				case 32:
					VersionCompression = (byte)cParameterReader.valorNum;
					break;
				case 33:
					PortUDP = (ushort)cParameterReader.valorNum;
					break;
				case 34:
					VersionUDP = (byte)cParameterReader.valorNum;
					break;
				case 35:
					VersionSourceExchange = (byte)cParameterReader.valorNum;
					break;
				case 36:
					VersionComments = (byte)cParameterReader.valorNum;
					break;
				case 37:
					VersionExtendedRequests = (byte)cParameterReader.valorNum;
					break;
				case 38:
					IDClientCompatible = cParameterReader.valorNum;
					break;
				case 85:
					ModVersion = cParameterReader.valorString;
					break;
				case 153:
					VersionLphant = cParameterReader.valorNum & 0xFFFFFF;
					break;
				}
			}
			if (VersionCompression == 0)
			{
				VersionSourceExchange = 0;
				VersionExtendedRequests = 0;
				VersionComments = 0;
				PortUDP = 0;
			}
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}
	}
	internal class CStartUpload
	{
		public CStartUpload(MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(85, binaryWriter);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CFileBlock
	{
		public uint start;

		public uint end;

		public byte[] FileHash;

		public byte[] buffer;

		public uint position;

		public bool compressed;

		public CFileBlock()
		{
			start = 0u;
			end = 0u;
			FileHash = null;
			buffer = null;
			position = 0u;
			compressed = false;
		}
	}
	internal class CFileBlockRequest
	{
		public ArrayList RequestedBlocks;

		public CFileBlockRequest(MemoryStream buffer)
		{
			if (buffer.Length == 40)
			{
				CFileBlock cFileBlock = new CFileBlock();
				CFileBlock cFileBlock2 = new CFileBlock();
				CFileBlock cFileBlock3 = new CFileBlock();
				RequestedBlocks = new ArrayList();
				BinaryReader binaryReader = new BinaryReader(buffer);
				byte[] fileHash = binaryReader.ReadBytes(16);
				cFileBlock.start = binaryReader.ReadUInt32();
				cFileBlock2.start = binaryReader.ReadUInt32();
				cFileBlock3.start = binaryReader.ReadUInt32();
				cFileBlock.end = binaryReader.ReadUInt32();
				cFileBlock2.end = binaryReader.ReadUInt32();
				cFileBlock3.end = binaryReader.ReadUInt32();
				cFileBlock.FileHash = fileHash;
				cFileBlock2.FileHash = fileHash;
				cFileBlock3.FileHash = fileHash;
				if (cFileBlock.end > cFileBlock.start)
				{
					RequestedBlocks.Add(cFileBlock);
				}
				if (cFileBlock2.end > cFileBlock2.start)
				{
					RequestedBlocks.Add(cFileBlock2);
				}
				if (cFileBlock3.end > cFileBlock3.start)
				{
					RequestedBlocks.Add(cFileBlock3);
				}
				binaryReader.Close();
				buffer.Close();
				binaryReader = null;
				buffer = null;
			}
		}

		public CFileBlockRequest(MemoryStream buffer, byte[] FileHash, ref CFileBlock block1, ref CFileBlock block2, ref CFileBlock block3)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(71, binaryWriter);
			binaryWriter.Write(FileHash);
			binaryWriter.Write(block1.start);
			binaryWriter.Write(block2.start);
			binaryWriter.Write(block3.start);
			binaryWriter.Write(block1.end + 1);
			binaryWriter.Write(block2.end + 1);
			binaryWriter.Write(block3.end + 1);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CSendBlock
	{
		public CSendBlock(MemoryStream data, uint start, uint end, byte[] FileHash, ref ArrayList UploadDataPackets)
		{
			BinaryReader binaryReader = new BinaryReader(data);
			while (start != end)
			{
				MemoryStream memoryStream = new MemoryStream();
				BinaryWriter binaryWriter = new BinaryWriter(memoryStream);
				DonkeyHeader donkeyHeader = new DonkeyHeader(70, binaryWriter);
				binaryWriter.Write(FileHash);
				uint num = ((end - start <= 10240) ? (end - start) : 10240u);
				binaryWriter.Write(start);
				binaryWriter.Write(start + num);
				binaryWriter.Write(binaryReader.ReadBytes((int)num));
				start += num;
				donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
				binaryWriter.Seek(0, SeekOrigin.Begin);
				donkeyHeader.Serialize(binaryWriter);
				UploadDataPackets.Add(memoryStream);
				binaryWriter = null;
				memoryStream = null;
			}
			binaryReader.Close();
			data.Close();
			data = null;
			binaryReader = null;
		}
	}
	internal class CCompressedPacket
	{
		public CCompressedPacket(ref MemoryStream packet)
		{
			byte[] out_buffer = null;
			BinaryReader binaryReader = new BinaryReader(packet);
			MemoryStream memoryStream = new MemoryStream();
			packet.Seek(0L, SeekOrigin.Begin);
			BinaryWriter binaryWriter = new BinaryWriter(memoryStream);
			binaryWriter.Write(binaryReader.ReadBytes(5));
			byte b = binaryReader.ReadByte();
			binaryWriter.Write(b);
			byte[] in_buffer = binaryReader.ReadBytes((int)packet.Length - 6);
			int num = CCompressedBlockSend.ComprimirBuffer(in_buffer, ref out_buffer);
			if (num + 6 < packet.Length)
			{
				binaryWriter.Write(out_buffer);
				memoryStream.Seek(0L, SeekOrigin.Begin);
				DonkeyHeader donkeyHeader = new DonkeyHeader(b, binaryWriter, Protocol.ProtocolType.Packet);
				donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
				binaryWriter.Seek(0, SeekOrigin.Begin);
				donkeyHeader.Serialize(binaryWriter);
				packet.Close();
				packet = memoryStream;
			}
		}
	}
	internal class CCompressedBlockSend
	{
		public static int ComprimirBuffer(byte[] in_buffer, ref byte[] out_buffer)
		{
			out_buffer = new byte[in_buffer.Length + 300];
			Deflater deflater = new Deflater();
			deflater.SetInput(in_buffer);
			deflater.Flush();
			deflater.Finish();
			int result = deflater.Deflate(out_buffer, 0, in_buffer.Length + 300);
			deflater = null;
			return result;
		}

		public static int ComprimirBuffer2(byte[] in_buffer, ref byte[] out_buffer)
		{
			try
			{
				MemoryStream memoryStream = new MemoryStream();
				Stream stream = new DeflaterOutputStream(memoryStream);
				stream.Write(in_buffer, 0, in_buffer.Length);
				stream.Close();
				out_buffer = memoryStream.ToArray();
				return out_buffer.Length;
			}
			catch
			{
				return in_buffer.Length;
			}
		}

		public CCompressedBlockSend(byte[] data, uint start, uint end, byte[] FileHash, ref ArrayList UploadDataPackets)
		{
			byte[] out_buffer = null;
			int num = ComprimirBuffer(data, ref out_buffer);
			if (num >= end - start)
			{
				out_buffer = null;
				MemoryStream data2 = new MemoryStream(data);
				new CSendBlock(data2, start, end, FileHash, ref UploadDataPackets);
				return;
			}
			MemoryStream memoryStream = new MemoryStream(out_buffer);
			end = start + (uint)num;
			BinaryReader binaryReader = new BinaryReader(memoryStream);
			while (start != end)
			{
				MemoryStream memoryStream2 = new MemoryStream();
				BinaryWriter binaryWriter = new BinaryWriter(memoryStream2);
				DonkeyHeader donkeyHeader = new DonkeyHeader(64, binaryWriter, Protocol.ProtocolType.eMule);
				binaryWriter.Write(FileHash);
				uint num2 = ((end - start <= 10240) ? (end - start) : 10240u);
				binaryWriter.Write(start);
				binaryWriter.Write(num);
				byte[] buffer = binaryReader.ReadBytes((int)num2);
				binaryWriter.Write(buffer);
				start += num2;
				donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
				binaryWriter.Seek(0, SeekOrigin.Begin);
				donkeyHeader.Serialize(binaryWriter);
				UploadDataPackets.Add(memoryStream2);
				binaryWriter = null;
				memoryStream2 = null;
			}
			binaryReader.Close();
			memoryStream.Close();
			memoryStream = null;
			binaryReader = null;
		}
	}
	internal class CReceivedBlock
	{
		public uint Start;

		public uint End;

		public byte[] FileHash;

		public byte[] Data;

		public CReceivedBlock()
		{
		}

		public CReceivedBlock(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			FileHash = binaryReader.ReadBytes(16);
			Start = binaryReader.ReadUInt32();
			End = binaryReader.ReadUInt32();
			Data = binaryReader.ReadBytes((int)(End - Start + 1));
			binaryReader.Close();
			buffer.Close();
			buffer = null;
		}
	}
	internal class CNoFile
	{
		public CNoFile(MemoryStream buffer, byte[] FileHash)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(72, binaryWriter);
			binaryWriter.Write(FileHash);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CReceivedCompressedBlock
	{
		public uint Start;

		public uint End;

		public byte[] FileHash;

		public byte[] Data;

		public CReceivedCompressedBlock(ref MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			FileHash = binaryReader.ReadBytes(16);
			Start = binaryReader.ReadUInt32();
			End = binaryReader.ReadUInt32() + Start;
			Data = binaryReader.ReadBytes((int)buffer.Length - (int)buffer.Position + 1);
			binaryReader.Close();
			buffer.Close();
			buffer = null;
		}

		public static int Uncompress(ref byte[] Data)
		{
			int num = Data.Length * 10 + 300;
			if (num > 50000)
			{
				num = 50000;
			}
			byte[] array = new byte[num];
			MemoryStream memoryStream = new MemoryStream(Data);
			InflaterInputStream inflaterInputStream = new InflaterInputStream(memoryStream);
			int num2 = 0;
			MemoryStream memoryStream2 = new MemoryStream();
			int num3;
			do
			{
				if (inflaterInputStream.Position == Data.Length)
				{
					num3 = 0;
				}
				else
				{
					try
					{
						num3 = inflaterInputStream.Read(array, 0, array.Length);
					}
					catch
					{
						num3 = 0;
					}
				}
				if (num3 > 0)
				{
					memoryStream2.Write(array, 0, num3);
				}
				num2 += num3;
			}
			while (num3 > 0);
			if (num2 == 0)
			{
				return 0;
			}
			inflaterInputStream.Close();
			inflaterInputStream = null;
			memoryStream.Close();
			memoryStream = null;
			Data = null;
			Data = new byte[num2];
			memoryStream2.Seek(0L, SeekOrigin.Begin);
			memoryStream2.Read(Data, 0, num2);
			memoryStream2.Close();
			memoryStream2 = null;
			return num2;
		}
	}
	internal class CMuleQR
	{
		private ushort QR;

		public CMuleQR(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			QR = binaryReader.ReadUInt16();
		}

		public CMuleQR(MemoryStream buffer, ushort QR)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(96, binaryWriter, Protocol.ProtocolType.eMule);
			binaryWriter.Write(QR);
			byte[] buffer2 = new byte[10];
			binaryWriter.Write(buffer2);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CQueueFullUDP
	{
		public CQueueFullUDP(MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			binaryWriter.Write((byte)197);
			binaryWriter.Write((byte)147);
		}
	}
	internal class CFileNotFoundUDP
	{
		public CFileNotFoundUDP(MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			binaryWriter.Write((byte)197);
			binaryWriter.Write((byte)146);
		}
	}
	internal class CQueuePositionUDP
	{
		public CQueuePositionUDP(MemoryStream buffer, ushort queuePosition, byte[] partes, byte version)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			binaryWriter.Write((byte)197);
			binaryWriter.Write((byte)145);
			if (version > 3 && partes != null)
			{
				CFileStatus.WriteFileStatus(binaryWriter, partes);
			}
			binaryWriter.Write(queuePosition);
		}
	}
	internal class CFileReaskUDP
	{
		public byte[] partes;

		public byte[] FileHash;

		public CFileReaskUDP(MemoryStream buffer, byte[] FileHash, byte version, byte[] partes)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			binaryWriter.Write((byte)197);
			binaryWriter.Write((byte)144);
			binaryWriter.Write(FileHash);
			if (version > 3)
			{
				CFileRequest.WriteFileStatus(partes, binaryWriter);
			}
			if (version == 3)
			{
				binaryWriter.Write((ushort)0);
			}
		}

		public CFileReaskUDP(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			if (buffer.Length >= 16)
			{
				FileHash = binaryReader.ReadBytes(16);
				if (buffer.Length != 18 && buffer.Length > 18)
				{
					partes = CFileRequest.ReadFileStatus(binaryReader);
				}
			}
		}
	}
	public struct stDatosFuente
	{
		public uint IP;

		public ushort Port;

		public uint ServerIP;

		public ushort ServerPort;
	}
	internal class CRequestSourceExchange
	{
		public byte[] FileHash;

		public CRequestSourceExchange(MemoryStream buffer, byte[] FileHash)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(129, Protocol.ProtocolType.eMule);
			donkeyHeader.Packetlength = 17u;
			donkeyHeader.Serialize(binaryWriter);
			binaryWriter.Write(FileHash);
		}

		public CRequestSourceExchange(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			FileHash = binaryReader.ReadBytes(16);
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}
	}
	internal class CSourceExchangeResponse
	{
		public byte[] FileHash;

		public ushort nSources;

		public stDatosFuente[] Sources;

		public CSourceExchangeResponse(MemoryStream buffer, int version)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			FileHash = binaryReader.ReadBytes(16);
			nSources = binaryReader.ReadUInt16();
			Sources = new stDatosFuente[nSources];
			for (int i = 0; i != nSources; i++)
			{
				Sources[i].IP = binaryReader.ReadUInt32();
				Sources[i].Port = binaryReader.ReadUInt16();
				Sources[i].ServerIP = binaryReader.ReadUInt32();
				Sources[i].ServerPort = binaryReader.ReadUInt16();
				if (version > 1)
				{
					binaryReader.ReadBytes(16);
				}
			}
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}

		public CSourceExchangeResponse(MemoryStream buffer, byte[] FileHash, uint RequesterID, ushort RequesterPort, int version)
		{
			ArrayList arrayList = new ArrayList();
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(130, binaryWriter, Protocol.ProtocolType.eMule);
			CElement cElement = CKernel.FilesList[FileHash];
			nSources = 0;
			binaryWriter.Write(FileHash);
			binaryWriter.Write(nSources);
			uint uInt = CKernel.Preferences.GetUInt("ID");
			if (cElement != null && cElement.SourcesList != null)
			{
				lock (cElement.SourcesList.SyncRoot())
				{
					foreach (CClient sources in cElement.SourcesList)
					{
						if (sources.DownloadState != Protocol.DownloadState.None && sources.UserID > 16777216 && sources.UserHash != null && sources.UserID != RequesterID && sources.UserID != uInt)
						{
							arrayList.Add(sources);
							nSources++;
						}
						if (nSources >= 200)
						{
							break;
						}
					}
				}
				if (nSources < 200)
				{
					for (int i = 0; i < CKernel.Queue.Count; i++)
					{
						CClient cClient2 = CKernel.Queue[i];
						if (cClient2.UploadElement == cElement && cClient2.UserID > 16777216 && cClient2.DownloadState == Protocol.DownloadState.OnQueue && cClient2.UserHash != null && cClient2.UserID != RequesterID && cClient2.UserID != uInt)
						{
							if (!arrayList.Contains(cClient2))
							{
								arrayList.Add(cClient2);
							}
							nSources++;
						}
						if (nSources >= 200)
						{
							break;
						}
					}
				}
			}
			foreach (CClient item in arrayList)
			{
				binaryWriter.Write(item.UserID);
				binaryWriter.Write(item.Port);
				binaryWriter.Write(item.ServerIP);
				binaryWriter.Write(item.ServerPort);
				if (version > 1)
				{
					binaryWriter.Write(item.UserHash);
				}
			}
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
			binaryWriter.Seek(16, SeekOrigin.Current);
			binaryWriter.Write((ushort)arrayList.Count);
		}
	}
	internal class CComment
	{
		public byte rating;

		public string comment;

		public CComment(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			rating = binaryReader.ReadByte();
			int num = binaryReader.ReadInt32();
			if (num > 150)
			{
				num = 150;
			}
			if (num == 0)
			{
				comment = "";
			}
			else
			{
				byte[] bytes = binaryReader.ReadBytes(num);
				comment = Encoding.UTF8.GetString(bytes);
			}
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}

		public CComment(MemoryStream buffer, byte rating, string comment)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(97, binaryWriter, Protocol.ProtocolType.eMule);
			binaryWriter.Write(rating);
			if (comment != null && comment.Length > 0)
			{
				if (comment.Length > 150)
				{
					comment = comment.Substring(0, 150);
				}
				byte[] bytes = Encoding.UTF8.GetBytes(comment);
				binaryWriter.Write((uint)bytes.Length);
				binaryWriter.Write(bytes);
			}
			else
			{
				binaryWriter.Write(0u);
			}
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CClientMessage
	{
		public string Message;

		public CClientMessage(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			ushort num = binaryReader.ReadUInt16();
			if (num > 128)
			{
				num = 128;
			}
			if (num == 0)
			{
				Message = "";
			}
			else
			{
				byte[] bytes = binaryReader.ReadBytes(num);
				UTF8Encoding uTF8Encoding = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);
				try
				{
					Message = uTF8Encoding.GetString(bytes);
				}
				catch
				{
					Message = Encoding.Default.GetString(bytes);
				}
			}
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}

		public CClientMessage(MemoryStream buffer, string message)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(78, binaryWriter, Protocol.ProtocolType.eDonkey);
			if (message.Length > 128)
			{
				Message = message.Substring(0, 128);
			}
			byte[] bytes = Encoding.UTF8.GetBytes(message);
			binaryWriter.Write((ushort)bytes.Length);
			binaryWriter.Write(bytes);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CCrumbSetRequest
	{
		public byte[] FileHash;

		public CCrumbSetRequest(MemoryStream buffer)
		{
			if (buffer.Length == 16)
			{
				FileHash = new byte[16];
				buffer.Read(FileHash, 0, 16);
				buffer.Close();
				buffer = null;
			}
		}

		public CCrumbSetRequest(byte[] Hash, MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(105, binaryWriter);
			binaryWriter.Write(Hash, 0, 16);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CCrumbSetResponse
	{
		public CCrumbSetResponse(MemoryStream buffer, CFile File)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(82, binaryWriter);
			binaryWriter.Write(File.FileHash);
			binaryWriter.Write((byte)1);
			foreach (byte[] item in File.HashSet)
			{
				binaryWriter.Write(item);
			}
			binaryWriter.Write((byte)1);
			foreach (byte[] item2 in File.CrumbsHashSet)
			{
				binaryWriter.Write(item2);
			}
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}

		public CCrumbSetResponse(MemoryStream buffer, ref CFile File)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			byte[] Hash = binaryReader.ReadBytes(16);
			if (!CKernel.SameHash(ref Hash, ref File.FileHash) || binaryReader.ReadByte() != 1)
			{
				return;
			}
			ArrayList arrayList = new ArrayList();
			ArrayList arrayList2 = new ArrayList();
			if (binaryReader.PeekChar() < 0)
			{
				arrayList.Add(Hash);
				if (File.HashSetNeeded())
				{
					File.HashSet = arrayList;
				}
				arrayList2.Add(Hash);
				File.CrumbsHashSet = arrayList;
				return;
			}
			for (int i = 0; i < CHash.GetChunksCount(File.FileSize); i++)
			{
				byte[] value = binaryReader.ReadBytes(16);
				arrayList.Add(value);
			}
			if (File.HashSetNeeded())
			{
				byte[] Hash2 = CHash.DoHashSetHash(arrayList);
				if (CKernel.SameHash(ref Hash2, ref File.FileHash))
				{
					File.HashSet = arrayList;
				}
			}
			if (binaryReader.ReadByte() == 1)
			{
				for (int j = 0; j < CHash.GetCrumbsCount(File.FileSize); j++)
				{
					byte[] value = binaryReader.ReadBytes(8);
					arrayList2.Add(value);
				}
				if (CHash.GetCrumbsCount(File.FileSize) == arrayList2.Count)
				{
					CLog.Log(Constants.Log.Verbose, "crumbset ok for " + File.FileName);
					File.CrumbsHashSet = arrayList2;
					binaryReader.Close();
					buffer.Close();
					binaryReader = null;
					buffer = null;
				}
			}
		}
	}
	internal class CHordeSlotRequest
	{
		public byte[] FileHash;

		public CHordeSlotRequest(MemoryStream buffer)
		{
			if (buffer.Length == 16)
			{
				FileHash = new byte[16];
				buffer.Read(FileHash, 0, 16);
				buffer.Close();
				buffer = null;
			}
		}

		public CHordeSlotRequest(byte[] Hash, MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(101, binaryWriter);
			binaryWriter.Write(Hash, 0, 16);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CMultipacket
	{
		public byte[] Hash;

		public byte[] Parts;

		public bool FileRequestIDAsked;

		public bool FileRequestAsked;

		public bool SourceRequestAsked;

		public string WebCacheName;

		public byte[] MasterKey;

		public CMultipacket(byte[] Hash, byte[] Parts, bool allowSourceExchange, MemoryStream buffer, string webCacheName, byte[] remoteMasterKey)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(146, binaryWriter, Protocol.ProtocolType.eMule);
			binaryWriter.Write(Hash, 0, 16);
			binaryWriter.Write((byte)88);
			CFileRequest.WriteFileStatus(Parts, binaryWriter);
			binaryWriter.Write((byte)79);
			if (allowSourceExchange)
			{
				binaryWriter.Write((byte)129);
			}
			if (webCacheName.Length > 0)
			{
				binaryWriter.Write((byte)103);
				byte[] bytes = Encoding.Default.GetBytes(webCacheName);
				binaryWriter.Write((ushort)bytes.Length);
				binaryWriter.Write(bytes);
				binaryWriter.Write((byte)104);
				binaryWriter.Write(remoteMasterKey);
			}
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}

		public CMultipacket(MemoryStream buffer)
		{
			FileRequestIDAsked = false;
			SourceRequestAsked = false;
			FileRequestAsked = false;
			WebCacheName = null;
			MasterKey = null;
			BinaryReader binaryReader = new BinaryReader(buffer);
			Hash = binaryReader.ReadBytes(16);
			while (binaryReader.PeekChar() >= 0)
			{
				switch (binaryReader.ReadByte())
				{
				case 88:
					Parts = CFileRequest.ReadFileStatus(binaryReader);
					FileRequestAsked = true;
					break;
				case 79:
					FileRequestIDAsked = true;
					break;
				case 129:
					SourceRequestAsked = true;
					break;
				case 103:
				{
					ushort count = binaryReader.ReadUInt16();
					byte[] bytes = binaryReader.ReadBytes(count);
					WebCacheName = Encoding.Default.GetString(bytes);
					WebCacheName.Trim();
					WebCacheName.ToLower();
					break;
				}
				case 104:
					MasterKey = binaryReader.ReadBytes(16);
					break;
				}
			}
		}
	}
	internal class CMultipacketAnswer
	{
		public CMultipacketAnswer(byte[] Hash, byte[] chunkStatus, string fileName, MemoryStream buffer, string webCacheName, byte[] remoteMasterKey)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(147, binaryWriter, Protocol.ProtocolType.eMule);
			binaryWriter.Write(Hash, 0, 16);
			if (fileName.Length > 0)
			{
				binaryWriter.Write((byte)89);
				byte[] bytes = Encoding.UTF8.GetBytes(fileName);
				binaryWriter.Write((ushort)bytes.Length);
				binaryWriter.Write(bytes);
			}
			if (chunkStatus != null)
			{
				binaryWriter.Write((byte)80);
				CFileStatus.WriteFileStatus(binaryWriter, chunkStatus);
			}
			if (webCacheName.Length > 0)
			{
				binaryWriter.Write((byte)103);
				byte[] bytes2 = Encoding.Default.GetBytes(webCacheName);
				binaryWriter.Write((ushort)bytes2.Length);
				binaryWriter.Write(bytes2);
				binaryWriter.Write((byte)104);
				binaryWriter.Write(remoteMasterKey);
			}
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CCmdCachedBlock
	{
		public uint Id;

		public uint IPProxy;

		public uint IPClient;

		public ushort PortClient;

		public byte[] FileHash;

		public uint StartOffset;

		public uint EndOffset;

		public byte[] RemoteKey;

		public CCmdCachedBlock(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			IPProxy = binaryReader.ReadUInt32();
			IPClient = binaryReader.ReadUInt32();
			PortClient = binaryReader.ReadUInt16();
			FileHash = binaryReader.ReadBytes(16);
			StartOffset = binaryReader.ReadUInt32();
			EndOffset = binaryReader.ReadUInt32();
			RemoteKey = binaryReader.ReadBytes(16);
			if (binaryReader.BaseStream.Position <= binaryReader.BaseStream.Length - 4)
			{
				Id = binaryReader.ReadUInt32();
			}
		}

		public CCmdCachedBlock()
		{
		}

		public CCmdCachedBlock(uint Id, uint IPProxy, uint IPClient, ushort PortClient, byte[] FileHash, uint StartOffset, uint EndOffset, byte[] RemoteKey, MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			binaryWriter.Write((byte)87);
			binaryWriter.Write(byte.MaxValue);
			binaryWriter.Write(IPProxy);
			binaryWriter.Write(IPClient);
			binaryWriter.Write(PortClient);
			binaryWriter.Write(FileHash);
			binaryWriter.Write(StartOffset);
			binaryWriter.Write(EndOffset);
			binaryWriter.Write(RemoteKey);
			binaryWriter.Write(Id);
		}
	}
	internal class CCCmdCachedMultiBlockFile
	{
		public ArrayList Blocks;

		public ushort n;

		public CCCmdCachedMultiBlockFile(MemoryStream buffer)
		{
			Blocks = new ArrayList();
			BinaryReader binaryReader = new BinaryReader(buffer);
			n = binaryReader.ReadUInt16();
			uint iPProxy = binaryReader.ReadUInt32();
			byte[] fileHash = binaryReader.ReadBytes(16);
			for (int i = 0; i < n; i++)
			{
				CCmdCachedBlock value = new CCmdCachedBlock
				{
					IPProxy = iPProxy,
					IPClient = binaryReader.ReadUInt32(),
					PortClient = binaryReader.ReadUInt16(),
					FileHash = fileHash,
					StartOffset = binaryReader.ReadUInt32(),
					EndOffset = binaryReader.ReadUInt32(),
					RemoteKey = binaryReader.ReadBytes(16),
					Id = binaryReader.ReadUInt32()
				};
				Blocks.Add(value);
			}
		}

		public CCCmdCachedMultiBlockFile(ArrayList cachedBlocks, uint IPProxy, byte[] fileHash, byte[] fileStatus, MemoryStream buffer)
		{
			if (cachedBlocks == null || cachedBlocks.Count == 0)
			{
				return;
			}
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(33, binaryWriter, Protocol.ProtocolType.lphant);
			n = 0;
			binaryWriter.Write(n);
			binaryWriter.Write(IPProxy);
			binaryWriter.Write(fileHash);
			foreach (CCachedBlock cachedBlock in cachedBlocks)
			{
				if (cachedBlock.Element != null && cachedBlock.Element.File != null && CKernel.SameHash(ref fileHash, ref cachedBlock.Element.File.FileHash))
				{
					uint chunkNumberAt = CHash.GetChunkNumberAt(cachedBlock.StartOffset);
					if (fileStatus[chunkNumberAt] == 0)
					{
						binaryWriter.Write(cachedBlock.IPClient);
						binaryWriter.Write(cachedBlock.PortClient);
						binaryWriter.Write(cachedBlock.StartOffset);
						binaryWriter.Write(cachedBlock.EndOffset);
						binaryWriter.Write(cachedBlock.Key);
						binaryWriter.Write(cachedBlock.ID);
						n++;
					}
				}
			}
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
			binaryWriter.Write(n);
		}
	}
	internal class CServerHello
	{
		public CServerHello(MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(1, binaryWriter);
			binaryWriter.Write(CKernel.Preferences.GetByteArray("UserHash"));
			binaryWriter.Write(CKernel.Preferences.GetUInt("ID"));
			binaryWriter.Write(CKernel.Preferences.GetUShort("TCPPort"));
			uint value = 5u;
			binaryWriter.Write(value);
			new ParameterWriter(1, CKernel.Preferences.GetString("UserName"), binaryWriter);
			new ParameterWriter(17, 60u, binaryWriter);
			new ParameterWriter(15, CKernel.Preferences.GetUShort("TCPPort"), binaryWriter);
			new ParameterWriter(32, 5u, binaryWriter);
			new ParameterWriter(251, 335814656u, binaryWriter);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CServerStatus
	{
		public uint Users;

		public uint Files;

		public CServerStatus(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			Users = binaryReader.ReadUInt32();
			Files = binaryReader.ReadUInt32();
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}
	}
	internal class CServerDescription
	{
		public string Name;

		public string Description;

		public CServerDescription(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			binaryReader.ReadBytes(30);
			short count = binaryReader.ReadInt16();
			Name = Encoding.ASCII.GetString(binaryReader.ReadBytes(count));
			binaryReader.ReadBytes(4);
			count = binaryReader.ReadInt16();
			Description = Encoding.ASCII.GetString(binaryReader.ReadBytes(count));
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}
	}
	internal class CServerServerList
	{
		public byte NewServers;

		public CServerServerList(MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(20, binaryWriter);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}

		public CServerServerList(MemoryStream buffer, CServersList ServerList)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			byte b = binaryReader.ReadByte();
			NewServers = 0;
			try
			{
				for (int i = 0; i != b; i++)
				{
					uint ip = binaryReader.ReadUInt32();
					ushort port = binaryReader.ReadUInt16();
					if (ServerList.Add(ip, port) != null)
					{
						NewServers++;
					}
				}
			}
			catch
			{
			}
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}
	}
	internal class CServerPublishFiles
	{
		public uint LastFilePublished;

		public CServerPublishFiles(MemoryStream buffer, CFilesList FilesList, uint startIndex)
		{
			LastFilePublished = startIndex;
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(21, binaryWriter);
			binaryWriter.Write((uint)FilesList.Count);
			uint num = 0u;
			int num2 = 0;
			lock (FilesList.Values.SyncRoot)
			{
				foreach (CElement value in FilesList.Values)
				{
					num2++;
					if (num2 >= startIndex)
					{
						if (m_AddFileToPacket(binaryWriter, value))
						{
							num++;
						}
						LastFilePublished++;
						if (num >= 200)
						{
							break;
						}
					}
				}
			}
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
			binaryWriter.Write(num);
			CLog.Log(Constants.Log.Info, "FIL_PUBLISHED", num);
		}

		public CServerPublishFiles(MemoryStream buffer, CElement element)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(21, binaryWriter);
			binaryWriter.Write(1);
			m_AddFileToPacket(binaryWriter, element);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
			binaryWriter.Write(1);
			CLog.Log(Constants.Log.Info, "FIL_PUBLISHED", 1);
		}

		private bool m_AddFileToPacket(BinaryWriter writer, CElement element)
		{
			try
			{
				if (!element.File.Empty)
				{
					writer.Write(element.File.FileHash);
					if (element.File.Completed)
					{
						writer.Write(4227595259u);
						writer.Write((ushort)64507);
					}
					else
					{
						writer.Write(4244438268u);
						writer.Write((ushort)64764);
					}
					uint num = 2u;
					if (element.File.Details.ListDetails.ContainsKey(Constants.Avi.Length))
					{
						num++;
					}
					if (element.File.Details.ListDetails.ContainsKey(Constants.Avi.VBitrate))
					{
						num++;
					}
					if (element.File.Details.ListDetails.ContainsKey(Constants.Avi.VCodec))
					{
						num++;
					}
					writer.Write(num);
					new ParameterWriter(1, element.File.FileName, writer);
					new ParameterWriter(2, element.File.FileSize, writer);
					if (element.File.Details.Type == 1)
					{
						if (element.File.Details.ListDetails.ContainsKey(Constants.Avi.Length))
						{
							new ParameterWriter(Protocol.FileExtraTags.length.ToString(), (string)element.File.Details.ListDetails[Constants.Avi.Length], writer);
						}
						if (element.File.Details.ListDetails.ContainsKey(Constants.Avi.VBitrate))
						{
							new ParameterWriter(Protocol.FileExtraTags.bitrate.ToString(), Convert.ToUInt32(((string)element.File.Details.ListDetails[Constants.Avi.VBitrate]).Replace(" Kbps", "")), writer);
						}
						if (element.File.Details.ListDetails.ContainsKey(Constants.Avi.VCodec))
						{
							new ParameterWriter(Protocol.FileExtraTags.codec.ToString(), (string)element.File.Details.ListDetails[Constants.Avi.VCodec], writer);
						}
					}
					return true;
				}
			}
			catch (Exception)
			{
			}
			return false;
		}
	}
	internal class CServerAskSources
	{
		public CServerAskSources(byte[] FileHash, uint fileSize, MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			binaryWriter.Seek(0, SeekOrigin.End);
			DonkeyHeader donkeyHeader = new DonkeyHeader(25);
			donkeyHeader.Packetlength = 21u;
			donkeyHeader.Serialize(binaryWriter);
			binaryWriter.Write(FileHash);
			binaryWriter.Write(fileSize);
		}
	}
	internal class CServerRequestCallback
	{
		public CServerRequestCallback(uint ID, MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(28, binaryWriter);
			binaryWriter.Write(ID);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CServerRequestCallBackUDP
	{
		public CServerRequestCallBackUDP(uint ID, uint IP, ushort Port, MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			binaryWriter.Write((byte)227);
			binaryWriter.Write((byte)156);
			binaryWriter.Write(IP);
			binaryWriter.Write(Port);
			binaryWriter.Write(ID);
		}
	}
	internal class CServerAskSourcesUDP
	{
		public CServerAskSourcesUDP(byte[] FileHash, MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			binaryWriter.Write((byte)227);
			binaryWriter.Write((byte)154);
			binaryWriter.Write(FileHash);
		}

		public CServerAskSourcesUDP(ArrayList FilesHash, MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			binaryWriter.Write((byte)227);
			binaryWriter.Write((byte)154);
			foreach (byte[] item in FilesHash)
			{
				binaryWriter.Write(item);
			}
		}
	}
	internal class CServerRequestPingUDP
	{
		public uint rndvalping;

		public CServerRequestPingUDP(MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			binaryWriter.Write((byte)227);
			binaryWriter.Write((byte)150);
			Random random = new Random();
			rndvalping = (uint)(1437204480 + (ushort)random.Next());
			binaryWriter.Write(rndvalping);
		}
	}
	internal class CServerPingResponseUDP
	{
		public uint rndretval;

		public uint nUsers;

		public uint nfiles;

		public uint nMaxUsers;

		public CServerPingResponseUDP(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			rndretval = binaryReader.ReadUInt32();
			nUsers = binaryReader.ReadUInt32();
			nfiles = binaryReader.ReadUInt32();
			if (buffer.Length >= 16)
			{
				nMaxUsers = binaryReader.ReadUInt32();
			}
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}
	}
	internal class CServerRequestStatusUDP
	{
		public CServerRequestStatusUDP(MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			binaryWriter.Write((byte)227);
			binaryWriter.Write((byte)162);
		}
	}
	internal class CServerResponseStatusUDP
	{
		public string name;

		public string description;

		public CServerResponseStatusUDP(MemoryStream buffer)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			ushort count = binaryReader.ReadUInt16();
			byte[] bytes = binaryReader.ReadBytes(count);
			name = Encoding.Default.GetString(bytes);
			count = binaryReader.ReadUInt16();
			bytes = binaryReader.ReadBytes(count);
			description = Encoding.Default.GetString(bytes);
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}
	}
	internal class CServerProcessSources
	{
		public CServerProcessSources(MemoryStream buffer, uint ServerIP, ushort ServerPort)
		{
			bool flag = true;
			BinaryReader binaryReader = new BinaryReader(buffer);
			do
			{
				byte[] fileHash = binaryReader.ReadBytes(16);
				byte b = binaryReader.ReadByte();
				while (b > 0)
				{
					uint iP = binaryReader.ReadUInt32();
					ushort port = binaryReader.ReadUInt16();
					b--;
					CKernel.ClientsList.AddClientToFile(iP, port, ServerIP, ServerPort, fileHash);
				}
				if (binaryReader.PeekChar() != 0 && binaryReader.PeekChar() != -1)
				{
					if (binaryReader.ReadByte() != 227)
					{
						flag = false;
					}
					if (binaryReader.PeekChar() == -1 || binaryReader.ReadByte() != 155)
					{
						flag = false;
					}
				}
				else
				{
					flag = false;
				}
			}
			while (flag);
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}
	}
	internal class CServerRequestSearch
	{
		private const byte typeNemonic1 = 3;

		private const short typeNemonic2 = 1;

		private const uint extensionNemonic = 262145u;

		private const uint avaibilityNemonic = 352321793u;

		private const uint minNemonic = 33554689u;

		private const uint maxNemonic = 33554690u;

		private const byte stringParameter = 1;

		private const byte typeParameter = 2;

		private const byte numericParameter = 3;

		private const short andParameter = 0;

		private const short orParameter = 256;

		private const short notParameter = 512;

		public CServerRequestSearch(MemoryStream buffer, string searchString, bool matchAnyWords, string type, uint maxSize, uint minSize, uint avaibility, string exclude, bool esUDP)
		{
			DonkeyHeader donkeyHeader = new DonkeyHeader(22);
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			if (esUDP)
			{
				binaryWriter.Write((byte)227);
				binaryWriter.Write((byte)146);
			}
			else
			{
				donkeyHeader.Serialize(binaryWriter);
			}
			if (type == "Any")
			{
				type = "";
			}
			int num = 0;
			string[] array = null;
			if (exclude.Length > 0)
			{
				array = exclude.Split(" ".ToCharArray());
				for (int i = 0; i < array.Length; i++)
				{
					if (array[i].Length > 0)
					{
						binaryWriter.Write((short)512);
					}
				}
			}
			if (searchString.Length > 0)
			{
				num++;
				if (num > 1)
				{
					binaryWriter.Write((short)0);
				}
			}
			if (type.Length > 0)
			{
				num++;
				if (num > 1)
				{
					binaryWriter.Write((short)0);
				}
			}
			if (minSize != 0)
			{
				num++;
				if (num > 1)
				{
					binaryWriter.Write((short)0);
				}
			}
			if (maxSize != 0)
			{
				num++;
				if (num > 1)
				{
					binaryWriter.Write((short)0);
				}
			}
			if (avaibility != 0)
			{
				num++;
				if (num > 1)
				{
					binaryWriter.Write((short)0);
				}
			}
			if (searchString.Length > 0)
			{
				string[] array2 = searchString.Split(" ".ToCharArray());
				if (matchAnyWords && array2.Length > 1)
				{
					for (int j = 0; j < array2.Length; j++)
					{
						if (j != array2.Length - 1)
						{
							binaryWriter.Write((short)256);
						}
						binaryWriter.Write((byte)1);
						byte[] bytes = Encoding.Default.GetBytes(array2[j]);
						binaryWriter.Write((ushort)bytes.Length);
						binaryWriter.Write(bytes);
					}
				}
				else
				{
					binaryWriter.Write((byte)1);
					byte[] bytes = Encoding.Default.GetBytes(searchString);
					binaryWriter.Write((ushort)bytes.Length);
					binaryWriter.Write(bytes);
				}
			}
			if (type.Length > 0)
			{
				binaryWriter.Write((byte)2);
				byte[] bytes2 = Encoding.Default.GetBytes(type);
				binaryWriter.Write((ushort)bytes2.Length);
				binaryWriter.Write(bytes2);
				binaryWriter.Write((short)1);
				binaryWriter.Write((byte)3);
			}
			if (minSize != 0)
			{
				binaryWriter.Write((byte)3);
				binaryWriter.Write(minSize);
				binaryWriter.Write(33554689u);
			}
			if (maxSize != 0)
			{
				binaryWriter.Write((byte)3);
				binaryWriter.Write(maxSize);
				binaryWriter.Write(33554690u);
			}
			if (avaibility != 0)
			{
				binaryWriter.Write((byte)3);
				binaryWriter.Write(avaibility);
				binaryWriter.Write(352321793u);
			}
			if (exclude.Length > 0 && array != null)
			{
				for (int k = 0; k < array.Length; k++)
				{
					binaryWriter.Write((byte)1);
					byte[] bytes3 = Encoding.Default.GetBytes(array[k]);
					binaryWriter.Write((ushort)bytes3.Length);
					binaryWriter.Write(bytes3);
				}
			}
			if (!esUDP)
			{
				donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
				binaryWriter.Seek(0, SeekOrigin.Begin);
				donkeyHeader.Serialize(binaryWriter);
			}
		}
	}
	internal class CServerCallbackResponse
	{
		public uint IP;

		public ushort Port;

		public CServerCallbackResponse(MemoryStream buffer)
		{
			if (buffer.Length == 6)
			{
				BinaryReader binaryReader = new BinaryReader(buffer);
				IP = binaryReader.ReadUInt32();
				Port = binaryReader.ReadUInt16();
				binaryReader.Close();
				buffer.Close();
				binaryReader = null;
				buffer = null;
			}
		}
	}
	internal class CServerSearchResults
	{
		public CServerSearchResults(MemoryStream buffer, CSearcher search, bool esUDP)
		{
			BinaryReader binaryReader = new BinaryReader(buffer);
			if (!esUDP)
			{
				uint num = binaryReader.ReadUInt32();
				for (uint num2 = 0u; num2 < num; num2++)
				{
					m_ExtractResult(binaryReader, search);
				}
				search.OnTCPSearchEnded();
			}
			else
			{
				m_ExtractResult(binaryReader, search);
				while (binaryReader.PeekChar() != 0 && binaryReader.PeekChar() != -1 && binaryReader.ReadByte() == 227 && binaryReader.PeekChar() != -1 && binaryReader.ReadByte() == 153)
				{
					m_ExtractResult(binaryReader, search);
				}
			}
			binaryReader.Close();
			buffer.Close();
			binaryReader = null;
			buffer = null;
		}

		private uint m_ExtractResult(BinaryReader reader, CSearcher search)
		{
			byte[] hash = reader.ReadBytes(16);
			uint ip = reader.ReadUInt32();
			ushort port = reader.ReadUInt16();
			uint num = reader.ReadUInt32();
			string name = "?";
			uint num2 = 0u;
			uint num3 = 1u;
			string codec = "";
			uint bitrate = 0u;
			string length = "";
			uint num4 = 0u;
			for (uint num5 = 0u; num5 != num; num5++)
			{
				CParameterReader cParameterReader = new CParameterReader(reader);
				switch ((Protocol.FileTag)cParameterReader.id)
				{
				case Protocol.FileTag.Name:
					name = cParameterReader.valorString;
					continue;
				case Protocol.FileTag.Size:
					num2 = cParameterReader.valorNum;
					continue;
				case Protocol.FileTag.Sources:
					num3 = cParameterReader.valorNum;
					continue;
				case Protocol.FileTag.Completed:
					num4 = cParameterReader.valorNum;
					continue;
				}
				if (cParameterReader.nombreParam == Protocol.FileExtraTags.codec.ToString())
				{
					codec = cParameterReader.valorString;
				}
				else if (cParameterReader.nombreParam == Protocol.FileExtraTags.length.ToString())
				{
					length = cParameterReader.valorString;
				}
				else if (cParameterReader.nombreParam == Protocol.FileExtraTags.bitrate.ToString())
				{
					bitrate = cParameterReader.valorNum;
				}
			}
			if (num2 < 9728000 && num4 == 0)
			{
				num4 = num3;
			}
			search.AddFileFound(hash, name, num2, num3, codec, length, bitrate, num4, ip, port);
			return num3;
		}
	}
	internal class CServerQueryMoreResults
	{
		public CServerQueryMoreResults(MemoryStream buffer)
		{
			BinaryWriter binaryWriter = new BinaryWriter(buffer);
			DonkeyHeader donkeyHeader = new DonkeyHeader(33, binaryWriter);
			donkeyHeader.Packetlength = (uint)((int)binaryWriter.BaseStream.Length - (int)donkeyHeader.Packetlength + 1);
			binaryWriter.Seek(0, SeekOrigin.Begin);
			donkeyHeader.Serialize(binaryWriter);
		}
	}
	internal class CedonkeyComment
	{
		public string userName;

		public byte rating;

		public string strComment;
	}
	internal class CedonkeyComments : ArrayList
	{
		public CElement Element;

		public CedonkeyComments(CElement in_Element)
		{
			Element = in_Element;
		}

		public void NewComment(string userName, byte rating, string strComment)
		{
			if (!m_Contains(userName, rating, strComment))
			{
				CedonkeyComment cedonkeyComment = new CedonkeyComment();
				cedonkeyComment.userName = userName;
				cedonkeyComment.rating = rating;
				cedonkeyComment.strComment = strComment;
				Add(cedonkeyComment);
			}
		}

		public void RefreshList()
		{
			int i = 0;
			Clear();
			if (Element.SourcesList == null)
			{
				return;
			}
			for (; i < Element.SourcesList.Count(); i++)
			{
				CClient cClient = (CClient)Element.SourcesList.Item(i);
				if (cClient.Comment != null || cClient.Rating != 0)
				{
					NewComment(cClient.UserName, cClient.Rating, cClient.Comment);
				}
			}
		}

		private bool m_Contains(string userName, byte rating, string strComment)
		{
			IEnumerator enumerator = GetEnumerator();
			try
			{
				while (enumerator.MoveNext())
				{
					CedonkeyComment cedonkeyComment = (CedonkeyComment)enumerator.Current;
					if (cedonkeyComment.userName == userName && cedonkeyComment.rating == rating && cedonkeyComment.strComment == strComment)
					{
						return true;
					}
				}
			}
			finally
			{
				IDisposable disposable = enumerator as IDisposable;
				if (disposable != null)
				{
					disposable.Dispose();
				}
			}
			return false;
		}
	}
	internal class CConnection
	{
		protected class stSendingPacket
		{
			public byte[] Packet;

			public bool Freed;
		}

		private const int m_BuffSize = 3000;

		protected Socket m_socket;

		protected IPEndPoint m_EPremote;

		protected DonkeyHeader m_DonkeyHeader;

		protected CClient m_Client;

		private byte[] m_SendPacket;

		private int m_SendBytesPending;

		private int m_TotalSent;

		private int m_DownLimit;

		protected ArrayList m_SendPacketList;

		protected MemoryStream m_ReceptionStream;

		private bool m_HeaderPending;

		private long m_StreamPosition;

		protected byte[] m_ReceptionPacket;

		protected int m_Acumul;

		protected int m_Limit;

		private byte m_ntimeOuts;

		private DateTime m_LastPacket;

		public DateTime LastPacket => m_LastPacket;

		public uint IP => BitConverter.ToUInt32(m_EPremote.Address.GetAddressBytes(), 0);

		public int DownloadLimit
		{
			get
			{
				return m_DownLimit;
			}
			set
			{
				m_DownLimit = value;
			}
		}

		public bool Sending
		{
			get
			{
				if (m_socket != null && m_socket.Connected)
				{
					if (m_SendPacket == null)
					{
						if (m_SendPacketList.Count > 0)
						{
							return ((stSendingPacket)m_SendPacketList[0]).Freed;
						}
						return false;
					}
					return true;
				}
				return false;
			}
		}

		public bool Connected
		{
			get
			{
				if (m_socket != null)
				{
					return m_socket.Connected;
				}
				return false;
			}
		}

		public CConnection(Socket socket)
		{
			m_SendPacketList = ArrayList.Synchronized(new ArrayList());
			m_socket = socket;
			m_EPremote = (IPEndPoint)socket.RemoteEndPoint;
			CKernel.ConnectionsList.Add(this);
			m_ReceptionStream = new MemoryStream();
			m_HeaderPending = true;
			m_StreamPosition = 0L;
			m_ntimeOuts = 0;
			m_ResetTimeOut();
			m_DownLimit = (int)(CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f);
			ReceivePacket();
		}

		public CConnection(Socket socket, MemoryStream in_stream)
		{
			m_SendPacketList = ArrayList.Synchronized(new ArrayList());
			m_socket = socket;
			m_EPremote = (IPEndPoint)socket.RemoteEndPoint;
			CKernel.ConnectionsList.Add(this);
			m_ReceptionStream = in_stream;
			m_HeaderPending = true;
			m_StreamPosition = 0L;
			m_ntimeOuts = 0;
			m_ResetTimeOut();
			m_DownLimit = (int)(CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f);
		}

		internal CConnection(string strIP, int Port, CClient in_client)
		{
			IPAddress iPAddress = IPAddress.Parse(strIP);
			CreateConnection(BitConverter.ToUInt32(iPAddress.GetAddressBytes(), 0), Port, in_client);
		}

		internal CConnection(uint nIP, int Port, CClient in_client)
		{
			CreateConnection(nIP, Port, in_client);
		}

		private void CreateConnection(uint nIP, int Port, CClient in_client)
		{
			m_ReceptionStream = new MemoryStream();
			m_StreamPosition = 0L;
			m_ntimeOuts = 0;
			m_HeaderPending = true;
			m_DownLimit = (int)(CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f);
			m_SendPacketList = new ArrayList();
			m_socket = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp);
			IPAddress address = new IPAddress(nIP);
			m_EPremote = new IPEndPoint(address, Port);
			if (in_client != null)
			{
				m_Client = in_client;
			}
		}

		~CConnection()
		{
			if (m_socket != null && m_socket.Connected)
			{
				m_socket.Shutdown(SocketShutdown.Both);
				if (m_socket != null)
				{
					m_socket.Close();
				}
			}
		}

		protected void m_ResetTimeOut()
		{
			m_LastPacket = DateTime.Now;
		}

		public void ReOpenConnection()
		{
			m_socket = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp);
		}

		public void Connect()
		{
			try
			{
				if (!m_socket.Connected)
				{
					m_socket.BeginConnect(m_EPremote, OnConnected, null);
				}
			}
			catch
			{
				OnConnectionFail(1);
			}
		}

		protected virtual void OnConnected(IAsyncResult ar)
		{
			try
			{
				m_socket.EndConnect(ar);
				CKernel.ConnectionsList.Add(this);
				if (m_Client != null)
				{
					m_Client.OnConnected();
				}
				m_ResetTimeOut();
				ReceivePacket();
				if (m_SendPacketList.Count > 0)
				{
					stSendingPacket stSendingPacket = (stSendingPacket)m_SendPacketList[0];
					byte[] packet = stSendingPacket.Packet;
					m_SendPacketList.RemoveAt(0);
					SendPacket(packet, packet.Length);
				}
			}
			catch
			{
				OnConnectionFail(1);
			}
		}

		public void OnMiniTimeOut()
		{
			if (m_Client != null && m_Client.CanCloseConnection())
			{
				OnConnectionFail(6);
			}
		}

		public virtual void OnTimeOut()
		{
			if (m_Client != null && m_Client.DownloadState == Protocol.DownloadState.Downloading && m_ntimeOuts <= 5)
			{
				m_ntimeOuts++;
				m_ResetTimeOut();
			}
			else if (m_Client != null && m_Client.IsUploadingToWebCache && GetType().Name == "CConnection")
			{
				m_ResetTimeOut();
			}
			else if (m_Client != null && m_Client.IsDownloadingFromWebCache && GetType().Name == "CConnection")
			{
				m_ResetTimeOut();
			}
			else
			{
				OnConnectionFail(6);
			}
		}

		protected virtual void OnConnectionFail(byte reason)
		{
			if (m_Client != null)
			{
				m_Client.OnDisconnect(reason);
			}
			CloseConnection();
		}

		public void CloseConnection()
		{
			m_ntimeOuts = 0;
			m_SendPacketList.Clear();
			m_SendPacket = null;
			m_ReceptionPacket = null;
			CloseSocket();
			CKernel.ConnectionsList.Remove(this);
			m_Client = null;
		}

		public void CloseSocket()
		{
			try
			{
				if (m_socket != null && m_socket.Connected)
				{
					m_socket.Shutdown(SocketShutdown.Both);
					if (m_socket != null)
					{
						m_socket.Close();
					}
				}
			}
			catch
			{
			}
		}

		protected virtual void ReceivePacket()
		{
			if (m_DownLimit > 0 && m_DownLimit < 2000000)
			{
				if ((float)m_DownLimit > CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f)
				{
					m_Limit = (int)(CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f);
				}
				else
				{
					m_Limit = m_DownLimit;
				}
			}
			else
			{
				m_Limit = 2000000;
			}
			int num = m_Limit - m_Acumul;
			if (m_ReceptionPacket == null)
			{
				m_ReceptionPacket = new byte[3000];
			}
			int num2 = ((num > 3000) ? 3000 : num);
			try
			{
				m_socket.BeginReceive(m_ReceptionPacket, 0, num2, SocketFlags.None, OnPacketReceived, num2);
			}
			catch
			{
				OnConnectionFail(2);
			}
		}

		protected virtual void OnPacketReceived(IAsyncResult ar)
		{
			int num = 0;
			try
			{
				num = m_socket.EndReceive(ar);
				if (num == 0 || m_ReceptionPacket == null)
				{
					OnConnectionFail(3);
					return;
				}
			}
			catch
			{
				OnConnectionFail(2);
				return;
			}
			m_ReceptionStream.Write(m_ReceptionPacket, 0, num);
			m_ResetTimeOut();
			m_Acumul += num;
			if (num == (int)ar.AsyncState && m_Acumul < m_Limit && m_socket.Poll(100, SelectMode.SelectRead))
			{
				ReceivePacket();
				return;
			}
			bool handleConnection = true;
			while (m_ProcessReceptionStream(ref handleConnection))
			{
			}
			if (handleConnection)
			{
				if (m_Acumul >= m_Limit)
				{
					Thread.Sleep(200);
				}
				m_Acumul = 0;
				ReceivePacket();
			}
		}

		protected virtual bool m_ProcessReceptionStream(ref bool handleConnection)
		{
			if (m_HeaderPending && m_ReceptionStream.Length - m_StreamPosition >= 6)
			{
				m_ReceptionStream.Seek(m_StreamPosition, SeekOrigin.Begin);
				m_DonkeyHeader = new DonkeyHeader(m_ReceptionStream);
				if (m_DonkeyHeader.Packetlength > 200000 || (m_DonkeyHeader.eDonkeyID != Protocol.ProtocolType.eDonkey && m_DonkeyHeader.eDonkeyID != Protocol.ProtocolType.eMule && m_DonkeyHeader.eDonkeyID != Protocol.ProtocolType.Packet && m_DonkeyHeader.eDonkeyID != Protocol.ProtocolType.lphant))
				{
					if (m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.HTTP || m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.HTTPPOST)
					{
						handleConnection = false;
						new CWebCacheServerConnection(m_socket, m_ReceptionStream);
						CKernel.ConnectionsList.Remove(this);
						m_socket = null;
					}
					else
					{
						OnConnectionFail(5);
					}
					return false;
				}
				m_HeaderPending = false;
				m_ReceptionStream.Seek(0L, SeekOrigin.End);
			}
			if (!m_HeaderPending && m_ReceptionStream.Length - m_StreamPosition >= m_DonkeyHeader.Packetlength + 5)
			{
				m_ReceptionStream.Seek(m_StreamPosition + 6, SeekOrigin.Begin);
				byte[] packet = new byte[m_DonkeyHeader.Packetlength - 1];
				m_ReceptionStream.Read(packet, 0, (int)(m_DonkeyHeader.Packetlength - 1));
				m_HeaderPending = true;
				if (m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.eDonkey)
				{
					ProcessDonkeyPacket(ref packet);
				}
				else if (m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.eMule)
				{
					ProcessMulePacket(ref packet);
				}
				else if (m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.Packet)
				{
					CReceivedCompressedBlock.Uncompress(ref packet);
					ProcessMulePacket(ref packet);
				}
				else if (m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.lphant)
				{
					ProcesslphantPacket(ref packet);
				}
				else if (m_DonkeyHeader.eDonkeyID == Protocol.ProtocolType.WebCache)
				{
					ProcessWebCachePacket(ref packet);
				}
				m_DonkeyHeader = null;
				if (m_ReceptionStream.Position != m_ReceptionStream.Length)
				{
					if (m_ReceptionStream.Length > 10240)
					{
						byte[] array = new byte[m_ReceptionStream.Length - m_ReceptionStream.Position];
						m_ReceptionStream.Read(array, 0, array.Length);
						m_ReceptionStream.SetLength(0L);
						m_ReceptionStream.Write(array, 0, array.Length);
						m_StreamPosition = 0L;
						return true;
					}
					m_StreamPosition = m_ReceptionStream.Position;
					return true;
				}
				m_ReceptionStream.SetLength(0L);
				m_StreamPosition = 0L;
			}
			if (m_ReceptionStream.Position != m_ReceptionStream.Length)
			{
				m_ReceptionStream.Seek(0L, SeekOrigin.End);
			}
			return false;
		}

		public int GetNextFreedPacketSize()
		{
			int i = 0;
			int result = 0;
			lock (m_SendPacketList.SyncRoot)
			{
				for (; i < m_SendPacketList.Count; i++)
				{
					stSendingPacket stSendingPacket = (stSendingPacket)m_SendPacketList[i];
					if (!stSendingPacket.Freed)
					{
						result = stSendingPacket.Packet.Length;
						break;
					}
				}
			}
			return result;
		}

		public int FreeDataBlock()
		{
			if (m_SendPacketList.Count == 0)
			{
				return 0;
			}
			stSendingPacket stSendingPacket = (stSendingPacket)m_SendPacketList[0];
			if (!stSendingPacket.Freed && m_socket.Connected && m_SendPacket == null)
			{
				stSendingPacket.Freed = true;
				m_SendPacketList.RemoveAt(0);
				SendPacket(stSendingPacket.Packet, stSendingPacket.Packet.Length);
				return stSendingPacket.Packet.Length;
			}
			int i = 0;
			lock (m_SendPacketList.SyncRoot)
			{
				for (; i < m_SendPacketList.Count; i++)
				{
					stSendingPacket = (stSendingPacket)m_SendPacketList[i];
					if (!stSendingPacket.Freed)
					{
						stSendingPacket.Freed = true;
						return stSendingPacket.Packet.Length;
					}
				}
			}
			return 0;
		}

		public int SendDataPacket(MemoryStream buffer)
		{
			int num = 0;
			int num2 = 0;
			while (num < buffer.Length - 1)
			{
				num = num2 + 1300;
				if (num >= buffer.Length)
				{
					num = (int)buffer.Length - 1;
				}
				byte[] array = new byte[num - num2 + 1];
				Buffer.BlockCopy(buffer.GetBuffer(), num2, array, 0, num - num2 + 1);
				num2 = num + 1;
				stSendingPacket stSendingPacket = new stSendingPacket();
				stSendingPacket.Packet = array;
				stSendingPacket.Freed = false;
				m_SendPacketList.Add(stSendingPacket);
			}
			buffer.Close();
			buffer = null;
			return 0;
		}

		public void SendPacket(MemoryStream buffer)
		{
			if (m_Client != null && buffer.GetBuffer()[0] == 197 && m_Client.EmuleProtocol && buffer.Length > 1400)
			{
				new CCompressedPacket(ref buffer);
			}
			byte[] array = new byte[buffer.Length];
			Buffer.BlockCopy(buffer.GetBuffer(), 0, array, 0, array.Length);
			stSendingPacket stSendingPacket = new stSendingPacket();
			stSendingPacket.Packet = array;
			stSendingPacket.Freed = true;
			if (m_SendPacketList.Count == 0 && m_socket.Connected && m_SendPacket == null)
			{
				SendPacket(array, (int)buffer.Length);
			}
			else
			{
				m_SendPacketList.Add(stSendingPacket);
			}
			buffer.Close();
			buffer = null;
		}

		private void SendPacket(byte[] packet, int length)
		{
			if (!m_socket.Connected || m_SendPacket != null)
			{
				return;
			}
			m_SendPacket = packet;
			m_SendBytesPending = length;
			m_TotalSent = 0;
			try
			{
				m_socket.BeginSend(m_SendPacket, 0, m_SendBytesPending, SocketFlags.None, m_OnSentPacket, null);
			}
			catch
			{
				OnConnectionFail(2);
			}
		}

		private void m_OnSentPacket(IAsyncResult ar)
		{
			try
			{
				int num = m_socket.EndSend(ar);
				m_TotalSent += num;
				m_SendBytesPending -= num;
				m_ResetTimeOut();
				if (m_SendBytesPending > 0)
				{
					m_socket.BeginSend(m_SendPacket, num, m_SendBytesPending, SocketFlags.None, m_OnSentPacket, null);
					return;
				}
				m_SendPacket = null;
				if (m_SendPacketList.Count > 0 && ((stSendingPacket)m_SendPacketList[0]).Freed)
				{
					stSendingPacket stSendingPacket = (stSendingPacket)m_SendPacketList[0];
					byte[] packet = stSendingPacket.Packet;
					m_SendPacketList.RemoveAt(0);
					SendPacket(packet, packet.Length);
				}
			}
			catch
			{
				OnConnectionFail(2);
			}
		}

		protected virtual void ProcessDonkeyPacket(ref byte[] packet)
		{
			try
			{
				switch ((Protocol.ClientCommand)m_DonkeyHeader.Command)
				{
				case Protocol.ClientCommand.Hello:
					if (m_Client == null)
					{
						CReceiveHello cReceiveHello = new CReceiveHello(bRespuesta: false, new MemoryStream(packet));
						m_Client = CKernel.ClientsList.GetClient(cReceiveHello.UserID, cReceiveHello.UserPort, cReceiveHello.ServerIP, cReceiveHello.Hash);
						if (m_Client == null)
						{
							m_Client = new CClient(this);
							CKernel.ClientsList.AddClient(m_Client);
						}
						else
						{
							if (m_Client.connection != null && m_Client.connection.Connected && m_Client.connection != this)
							{
								m_Client.connection.CloseConnection();
							}
							m_Client.connection = this;
						}
					}
					_ = m_Client.connection;
					if (!m_Client.ProcessHello(response: false, packet) && m_Client.EmuleProtocol && CKernel.Preferences.GetBool("UseEmuleProtocol"))
					{
						m_Client.SendEmuleHello(isResponse: false);
					}
					m_Client.ResponseHello();
					break;
				case Protocol.ClientCommand.FileRequest:
					m_Client.ProcessFileRequest(packet);
					break;
				case Protocol.ClientCommand.HelloAnswer:
					m_Client.ProcessHello(response: true, packet);
					break;
				case Protocol.ClientCommand.SetRequestFileID:
					m_Client.ProcessRequestFileID(packet);
					break;
				case Protocol.ClientCommand.FileRequestAnswer:
					m_Client.ProcessFileInfo(packet, null, null);
					break;
				case Protocol.ClientCommand.FileState:
					m_Client.ProcessChunksStatus(packet, udpConnection: false, null);
					break;
				case Protocol.ClientCommand.HashSetAnswer:
					m_Client.ProcessHashSet(packet);
					break;
				case Protocol.ClientCommand.HashSetRequest:
					m_Client.SendHashSet();
					break;
				case Protocol.ClientCommand.AcceptUploadRequest:
				{
					if (m_Client.DownloadState == Protocol.DownloadState.OnQueue)
					{
						m_Client.RequestBlocks();
						break;
					}
					if (m_Client.DownFileHash != null)
					{
						m_Client.RequestBlocks();
						break;
					}
					if (m_Client.UpFileHash != null)
					{
						m_Client.DownFileHash = m_Client.UpFileHash;
						m_Client.RequestBlocks();
						break;
					}
					CSourceOld sourceOld = CKernel.SourcesOld.GetSourceOld(m_Client.UserHash);
					if (sourceOld != null)
					{
						m_Client.DownFileHash = sourceOld.FileHash;
						m_Client.DownFileChunks = sourceOld.FileChunks;
						m_Client.DownloadElement = null;
						m_Client.RequestBlocks();
					}
					break;
				}
				case Protocol.ClientCommand.OutOfPartRequest:
					m_Client.ProcessOutOfParts();
					break;
				case Protocol.ClientCommand.StartUploadRequest:
					m_Client.ProcessStartUploadRequest(packet);
					break;
				case Protocol.ClientCommand.RequestParts:
					m_Client.ProcessRequestParts(packet);
					break;
				case Protocol.ClientCommand.EndOfDownload:
				case Protocol.ClientCommand.CancelTransfer:
					m_Client.CancelUploadTransfer(enqueue: false);
					break;
				case Protocol.ClientCommand.SendingPart:
					m_Client.ReceiveBlock(packet);
					break;
				case Protocol.ClientCommand.QueueRank:
					m_Client.ProcessQR(packet);
					break;
				case Protocol.ClientCommand.FileRequestAnswerNoFile:
					m_Client.FileNotFound(packet);
					break;
				case Protocol.ClientCommand.ChangeClientID:
					m_Client.ProcessIDChange(packet);
					break;
				case Protocol.ClientCommand.AskSharedFiles:
					switch ((Constants.AllowViewShared)CKernel.Preferences.GetEnum("AllowViewShared", Constants.AllowViewShared.Nobody))
					{
					case Constants.AllowViewShared.All:
						m_Client.ProcessSharedListRequest();
						break;
					case Constants.AllowViewShared.Friends:
						if (m_Client.IsFriend)
						{
							m_Client.ProcessSharedListRequest();
						}
						break;
					}
					break;
				case Protocol.ClientCommand.AskSharedFilesAnswer:
					m_Client.ProcessSharedListResponse(packet);
					break;
				case Protocol.ClientCommand.Message:
					m_Client.ProcessChatMessage(packet);
					break;
				case Protocol.ClientCommand.CrumbSetResponse:
					m_Client.ProcessCrumbSetResponse(packet);
					break;
				case (Protocol.ClientCommand)255:
				{
					CCmdCachedBlock cachedBlock = new CCmdCachedBlock(new MemoryStream(packet));
					CKernel.WebCache.AddCachedBlock(cachedBlock, m_Client);
					break;
				}
				default:
					CLog.Log(Constants.Log.Verbose, "CLI_UNK_DONK_TCP_PACKET", m_DonkeyHeader.Command);
					break;
				case Protocol.ClientCommand.ChangeSlot:
					break;
				}
			}
			catch (Exception)
			{
			}
			packet = null;
		}

		protected virtual void ProcessMulePacket(ref byte[] packet)
		{
			try
			{
				switch ((Protocol.ClientCommandExt)m_DonkeyHeader.Command)
				{
				case Protocol.ClientCommandExt.eMuleInfo:
					m_Client.ProcessEmuleHello(packet, isResponse: false);
					break;
				case Protocol.ClientCommandExt.eMuleInfoAnswer:
					m_Client.ProcessEmuleHello(packet, isResponse: true);
					break;
				case Protocol.ClientCommandExt.QueueRanking:
					m_Client.ProcessEmuleQR(packet);
					break;
				case Protocol.ClientCommandExt.SourcesResult:
					m_Client.ProcessSources(packet);
					break;
				case Protocol.ClientCommandExt.CompressedPart:
					m_Client.ReceiveCompressedBlock(packet);
					break;
				case Protocol.ClientCommandExt.SourcesRequest:
					m_Client.ProcessSourceRequest(packet);
					break;
				case Protocol.ClientCommandExt.FileDescription:
					m_Client.ProcessComment(packet);
					break;
				case Protocol.ClientCommandExt.Multipacket:
					m_Client.ProcessMultiPacket(packet);
					break;
				case Protocol.ClientCommandExt.MultipacketAnswer:
					m_Client.ProcessMultiPacketAnswer(packet);
					break;
				default:
					CLog.Log(Constants.Log.Verbose, "CLI_UNK_EMULE_TCP_PACKET", m_DonkeyHeader.Command);
					break;
				}
			}
			catch (Exception)
			{
			}
			packet = null;
		}

		protected virtual void ProcessWebCachePacket(ref byte[] packet)
		{
			try
			{
				Protocol.ClientCommandExt command = (Protocol.ClientCommandExt)m_DonkeyHeader.Command;
				if (command == Protocol.ClientCommandExt.CachedBlock)
				{
					CCmdCachedBlock cachedBlock = new CCmdCachedBlock(new MemoryStream(packet));
					CKernel.WebCache.AddCachedBlock(cachedBlock, m_Client);
				}
				else
				{
					CLog.Log(Constants.Log.Verbose, "CLI_UNK_EMULE_TCP_PACKET", m_DonkeyHeader.Command);
				}
			}
			catch (Exception)
			{
			}
			packet = null;
		}

		protected virtual void ProcesslphantPacket(ref byte[] packet)
		{
			try
			{
				switch ((Protocol.ClientCommandExt2)m_DonkeyHeader.Command)
				{
				case Protocol.ClientCommandExt2.StartUploadRequestPartner:
					m_Client.ProcessStartUploadRequestPartner(packet);
					break;
				case Protocol.ClientCommandExt2.WebCacheFileMultiblock:
					m_Client.ProcessCachedBlocks(packet);
					break;
				default:
					CLog.Log(Constants.Log.Verbose, "CLI_UNK_EMULE_TCP_PACKET", m_DonkeyHeader.Command);
					break;
				}
			}
			catch (Exception)
			{
			}
			packet = null;
		}
	}
	internal class CConnectionsList
	{
		private bool m_Closing;

		private ArrayList m_ArrayList;

		public CConnectionsList()
		{
			m_ArrayList = ArrayList.Synchronized(new ArrayList());
			m_Closing = false;
		}

		public int Count()
		{
			return m_ArrayList.Count;
		}

		public void CloseAll()
		{
			m_Closing = true;
			lock (m_ArrayList.SyncRoot)
			{
				foreach (CConnection array in m_ArrayList)
				{
					array.CloseSocket();
				}
			}
			m_ArrayList.Clear();
		}

		public void Add(CConnection cn)
		{
			if (m_Closing)
			{
				cn.CloseSocket();
			}
			else
			{
				m_ArrayList.Add(cn);
			}
		}

		public void Remove(CConnection cn)
		{
			if (m_Closing)
			{
				cn.CloseSocket();
			}
			else
			{
				m_ArrayList.Remove(cn);
			}
		}

		public void CheckTimeOuts()
		{
			TimeSpan timeSpan = new TimeSpan(0, 0, 40);
			TimeSpan timeSpan2 = new TimeSpan(0, 0, 10);
			TimeSpan timeSpan3 = new TimeSpan(0, 0, 12);
			for (int i = 0; i < m_ArrayList.Count; i++)
			{
				CConnection cConnection = (CConnection)m_ArrayList[i];
				if (cConnection.Connected)
				{
					if (DateTime.Now - cConnection.LastPacket >= timeSpan)
					{
						cConnection.OnTimeOut();
					}
					else if (DateTime.Now - cConnection.LastPacket >= timeSpan2 && DateTime.Now - cConnection.LastPacket <= timeSpan3)
					{
						cConnection.OnMiniTimeOut();
					}
				}
			}
		}
	}
	internal class CFile
	{
		public byte[] FileHash;

		private Thread m_CompleteFileThread;

		private ArrayList m_HashSet;

		private ArrayList m_CrumbsHashSet;

		private byte[] m_ChunksStatus;

		private bool m_Completed = false;

		private string m_FileName;

		private string m_PartFileName;

		private string m_FileFolder;

		private string m_CompleteName;

		private string m_MetFile = "";

		private string m_CompleteNameMet = "";

		private uint m_FileSize;

		private uint m_Transferred;

		private uint m_LastSeenComplete;

		private uint m_FileType;

		private ushort m_NumChunks;

		private DateTime m_FileDate;

		private Protocol.FileState m_FileStatus;

		private Constants.Priority m_DownPriority;

		private Constants.Priority m_UpPriority;

		private bool m_isReadingFile = false;

		private bool m_isWritingFile = false;

		private FileStream m_MyFile;

		private bool m_LoadedFile = false;

		private bool m_ReadingReady = false;

		private bool m_isEmpty = true;

		private SortedList m_Gaps;

		private SortedList m_RequestingBlocks;

		private ArrayList m_UnknownParameters;

		private string m_MyComment;

		private byte m_MyRating;

		private ArrayList m_CorruptedChunks;

		private CFileDetails m_FileDetails;

		private Protocol.PartMet m_FileFormat;

		private uint m_CategoryID;

		private uint m_MaxSources;

		public sFileDetails Details => m_FileDetails.Details;

		public bool Empty => m_isEmpty;

		public bool Completed => m_Completed;

		public string FileName
		{
			get
			{
				return m_FileName;
			}
			set
			{
				if (!m_Completed)
				{
					m_FileName = value;
					m_FileDetails.FileName = m_FileName;
					return;
				}
				string directoryName = Path.GetDirectoryName(m_CompleteName);
				File.Move(m_CompleteName, Path.Combine(directoryName, value));
				m_FileName = value;
				m_FileDetails.FileName = m_FileName;
				m_CompleteName = Path.Combine(directoryName, value);
				CKernel.FilesList.SaveList("");
			}
		}

		public string CompleteName => m_CompleteName;

		public byte[] ChunksStatus
		{
			get
			{
				if (m_ChunksStatus == null || m_ChunksStatus.Length == 0)
				{
					m_ChunksStatus = new byte[CHash.GetChunksCount(m_FileSize)];
					for (int i = 0; i != m_ChunksStatus.Length; i++)
					{
						m_ChunksStatus[i] = 0;
					}
				}
				return m_ChunksStatus;
			}
		}

		public byte[] InterfaceChunkStatus
		{
			get
			{
				if (ChunksStatus != null)
				{
					byte[] array = (byte[])ChunksStatus.Clone();
					if (m_RequestingBlocks != null && m_RequestingBlocks.Count > 0)
					{
						for (int i = 0; i < m_RequestingBlocks.Count; i++)
						{
							byte b = (byte)CHash.GetChunkNumberAt((uint)m_RequestingBlocks.GetKey(i));
							if (array[b] != 2 && array[b] != 3)
							{
								array[b] = 4;
							}
						}
					}
					return array;
				}
				return null;
			}
		}

		public Protocol.FileState FileStatus
		{
			get
			{
				return m_FileStatus;
			}
			set
			{
				m_FileStatus = value;
				if (value != Protocol.FileState.Complete)
				{
					SaveMet();
				}
			}
		}

		public uint Transferred => m_Transferred;

		public ArrayList CrumbsHashSet
		{
			get
			{
				return m_CrumbsHashSet;
			}
			set
			{
				m_CrumbsHashSet = value;
			}
		}

		public ArrayList HashSet
		{
			get
			{
				return m_HashSet;
			}
			set
			{
				if (m_NumChunks == 0 && value != null)
				{
					m_NumChunks = (ushort)CHash.GetChunksCount(m_FileSize);
					m_ChunksStatus = new byte[m_NumChunks];
					for (int i = 0; i != m_ChunksStatus.Length; i++)
					{
						m_ChunksStatus[i] = 0;
					}
					m_HashSet = value;
				}
			}
		}

		public SortedList Gaps => m_Gaps;

		public SortedList RequestingBlocks => m_RequestingBlocks;

		public uint FileType => m_FileType;

		public uint FileSize => m_FileSize;

		public ushort NumChunks => m_NumChunks;

		public DateTime FileDate => m_FileDate;

		public Constants.Priority UpPriority
		{
			get
			{
				return m_UpPriority;
			}
			set
			{
				m_UpPriority = value;
			}
		}

		public Constants.Priority DownPriority
		{
			get
			{
				return m_DownPriority;
			}
			set
			{
				m_DownPriority = value;
			}
		}

		public string Comment
		{
			get
			{
				return m_MyComment;
			}
			set
			{
				m_MyComment = value;
				if (!m_Completed)
				{
					SaveMet();
				}
				lock (CKernel.Queue.List.SyncRoot)
				{
					foreach (CClient item in CKernel.Queue.List)
					{
						item.ResetSentComment();
					}
				}
			}
		}

		public byte Rating
		{
			get
			{
				return m_MyRating;
			}
			set
			{
				m_MyRating = value;
				if (!m_Completed)
				{
					SaveMet();
				}
				lock (CKernel.Queue.List.SyncRoot)
				{
					foreach (CClient item in CKernel.Queue.List)
					{
						item.ResetSentComment();
					}
				}
			}
		}

		public bool HasComment
		{
			get
			{
				if (m_MyRating <= 0 || m_MyRating >= 4)
				{
					if (m_MyComment != null)
					{
						return m_MyComment.Length > 0;
					}
					return false;
				}
				return true;
			}
		}

		public uint CategoryID
		{
			get
			{
				return m_CategoryID;
			}
			set
			{
				m_CategoryID = value;
			}
		}

		public uint MaxSources
		{
			get
			{
				if (m_MaxSources == 0)
				{
					return (uint)CKernel.Preferences.GetInt("MaxSourcesPerFile");
				}
				return m_MaxSources;
			}
			set
			{
				m_MaxSources = value;
			}
		}

		public uint MaxSourcesInt => m_MaxSources;

		public CFile()
		{
		}

		public CFile(byte[] in_FileHash, DateTime in_fecha, string in_m_FileFolder, string in_nombreFichero, uint in_m_FileSize, Constants.Priority in_Prioridad, byte permisos, ArrayList in_HashSet, string in_strComment, byte in_rating)
		{
			FileHash = in_FileHash;
			m_FileName = in_nombreFichero;
			m_FileFolder = in_m_FileFolder;
			m_FileSize = in_m_FileSize;
			m_Transferred = in_m_FileSize;
			m_FileStatus = Protocol.FileState.Complete;
			m_UpPriority = in_Prioridad;
			permisos = permisos;
			m_Completed = true;
			m_isEmpty = false;
			m_HashSet = in_HashSet;
			m_NumChunks = (ushort)CHash.GetChunksCount(m_FileSize);
			m_MyComment = in_strComment;
			m_MyRating = in_rating;
			m_ChunksStatus = new byte[m_NumChunks];
			for (int i = 0; i != m_ChunksStatus.Length; i++)
			{
				m_ChunksStatus[i] = 3;
			}
			m_CompleteName = Path.Combine(m_FileFolder, m_FileName);
			m_FileDate = default(DateTime);
			m_FileDate = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
			DateTime.Compare(in_fecha, m_FileDate);
			m_FileType = 2u;
			m_FileDetails = new CFileDetails(m_CompleteName, m_FileName);
			m_MaxSources = 0u;
		}

		public CFile(byte[] in_FileHash, string in_realfilename, uint in_FileSize)
		{
			string text = CKernel.Preferences.GetStringArray("TempFolders")[0];
			uint num = 1u;
			if (!Directory.Exists(text))
			{
				Directory.CreateDirectory(text);
			}
			while (File.Exists(Path.Combine(text, num.ToString("000") + ".part")))
			{
				num++;
			}
			string partFileName = num.ToString("000") + ".part";
			FileHash = in_FileHash;
			m_FileName = in_realfilename;
			m_PartFileName = partFileName;
			m_FileFolder = text;
			m_FileSize = in_FileSize;
			m_MyComment = "";
			m_CompleteName = Path.Combine(m_FileFolder, m_PartFileName);
			m_MetFile = m_PartFileName + ".met";
			m_CompleteNameMet = m_CompleteName + ".met";
			m_Transferred = 0u;
			m_UpPriority = Constants.Priority.Normal;
			m_DownPriority = Constants.Priority.Normal;
			m_NumChunks = 0;
			if (m_CreateWriteFile())
			{
				m_ChunksStatus = new byte[m_NumChunks];
				for (int i = 0; i != m_ChunksStatus.Length; i++)
				{
					m_ChunksStatus[i] = 0;
				}
				m_HashSet = new ArrayList(m_NumChunks);
				m_Gaps = new SortedList();
				m_RequestingBlocks = new SortedList();
				m_Gaps.Add(0u, m_FileSize - 1);
				m_FileDate = default(DateTime);
				m_FileDate = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
				SaveMet();
				SaveMetBackup();
			}
			m_CategoryID = CKernel.CategoriesList.GetAutoCategory(in_realfilename);
			m_FileDetails = new CFileDetails(m_CompleteName, m_FileName);
			m_FileType = 2u;
			m_MaxSources = 0u;
		}

		public CFile(string in_m_FileFolder, string in_filename)
		{
			m_PartFileName = in_filename;
			m_FileFolder = in_m_FileFolder;
			m_CompleteName = Path.Combine(m_FileFolder, m_PartFileName);
			m_MetFile = m_PartFileName + ".met";
			m_CompleteNameMet = m_CompleteName + ".met";
			m_MyComment = "";
			m_Gaps = new SortedList();
			m_UnknownParameters = new ArrayList();
			m_RequestingBlocks = new SortedList();
			m_MaxSources = 0u;
			if (m_LoadMet())
			{
				DateTime dateTime = default(DateTime);
				dateTime = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
				m_Completed = false;
				m_OpenFileWrite();
				m_LoadChunkStatus();
				if (DateTime.Compare(dateTime, m_FileDate) != 0)
				{
					m_FileDate = dateTime;
				}
				m_FileDetails = new CFileDetails(m_CompleteName, m_FileName);
				if (m_Gaps.Count == 0)
				{
					if (m_HashSet.Count > 0)
					{
						m_CheckCompleteFile();
					}
					else
					{
						m_Gaps.Add(0u, m_FileSize - 1);
					}
				}
			}
			else
			{
				FileHash = null;
				CLog.Log(Constants.Log.Notify, "Error loading MET file: " + m_CompleteNameMet);
			}
			m_FileType = 2u;
		}

		~CFile()
		{
			try
			{
				if (m_CompleteFileThread != null && m_CompleteFileThread.IsAlive)
				{
					m_CompleteFileThread.Abort();
				}
			}
			catch
			{
			}
			if (m_LoadedFile)
			{
				m_CloseFileWrite();
				SaveMet();
			}
		}

		private bool m_LoadMet()
		{
			return m_LoadMet(m_CompleteNameMet);
		}

		private void m_LoadMetParameters(BinaryReader reader)
		{
			uint num = reader.ReadUInt32();
			for (uint num2 = 0u; num2 != num; num2++)
			{
				CParameterReader cParameterReader = new CParameterReader(reader);
				_ = cParameterReader.nombreParam;
				_ = cParameterReader.id;
				switch ((Protocol.FileTag)cParameterReader.id)
				{
				case Protocol.FileTag.Name:
					m_FileName = cParameterReader.valorString;
					continue;
				case Protocol.FileTag.Size:
					m_FileSize = cParameterReader.valorNum;
					continue;
				case Protocol.FileTag.Priority:
					m_DownPriority = (Constants.Priority)cParameterReader.valorNum;
					continue;
				case Protocol.FileTag.UploadPriority:
					m_UpPriority = (Constants.Priority)cParameterReader.valorNum;
					continue;
				case Protocol.FileTag.Transfered:
					m_Transferred = cParameterReader.valorNum;
					continue;
				case Protocol.FileTag.LastSeenComplete:
					m_LastSeenComplete = cParameterReader.valorNum;
					continue;
				case Protocol.FileTag.State:
					m_FileStatus = (Protocol.FileState)cParameterReader.valorNum;
					continue;
				case Protocol.FileTag.Comment:
					m_MyComment = cParameterReader.valorString;
					continue;
				case Protocol.FileTag.Rating:
					m_MyRating = (byte)cParameterReader.valorNum;
					continue;
				case Protocol.FileTag.CorruptedPart:
					if (m_CorruptedChunks == null)
					{
						m_CorruptedChunks = new ArrayList();
					}
					m_CorruptedChunks.Add((int)cParameterReader.valorNum);
					continue;
				case Protocol.FileTag.Category:
					m_CategoryID = cParameterReader.valorNum;
					continue;
				}
				if (cParameterReader.nombreParam != null)
				{
					if ((byte)cParameterReader.nombreParam.ToCharArray()[0] == 9)
					{
						uint valorNum = cParameterReader.valorNum;
						cParameterReader = new CParameterReader(reader);
						num2++;
						if ((byte)cParameterReader.nombreParam.ToCharArray()[0] == 10)
						{
							uint valorNum2 = cParameterReader.valorNum;
							if (m_FileFormat != Protocol.PartMet.eDonkeyOld || cParameterReader.nombreParam.IndexOf(" ") <= 0)
							{
								m_AddGap(valorNum, valorNum2 - 1);
							}
						}
					}
					else if (cParameterReader.nombreParam == "lphantMaxSources")
					{
						m_MaxSources = cParameterReader.valorNum;
					}
					else if (cParameterReader.nombreParam == "lphantComment")
					{
						m_MyComment = cParameterReader.valorString;
					}
					else if (cParameterReader.nombreParam == "lphantRating")
					{
						m_MyRating = (byte)cParameterReader.valorNum;
					}
					else
					{
						m_UnknownParameters.Add(cParameterReader);
					}
				}
				else
				{
					m_UnknownParameters.Add(cParameterReader);
				}
			}
		}

		private void m_AddGap(uint start, uint end)
		{
			if (end >= m_FileSize)
			{
				end = m_FileSize - 1;
			}
			if (end == m_FileSize - 2)
			{
				end = m_FileSize - 1;
			}
			if (end >= start && end >= 0 && start >= 0 && end < m_FileSize && start < m_FileSize)
			{
				m_FillGap(start, end);
				m_Gaps.Add(start, end);
			}
		}

		private void m_RepairLphantOldGaps()
		{
			bool flag = false;
			if ((uint)m_Gaps.GetByIndex(m_Gaps.Count - 1) == m_FileSize - 2 && m_MyFile.Length <= m_FileSize - 2)
			{
				flag = true;
			}
			if (!flag)
			{
				for (int i = 0; i < m_Gaps.Count; i++)
				{
					if (!m_IsInGaps((uint)m_Gaps.GetByIndex(i) + 1, (uint)m_Gaps.GetByIndex(i) + 1) && (m_CorruptedChunks == null || (m_CorruptedChunks != null && !m_CorruptedChunks.Contains(((uint)m_Gaps.GetByIndex(i) + 1) / 9728000))) && m_MyFile.Length > (uint)m_Gaps.GetByIndex(i) + 1)
					{
						m_MyFile.Seek((uint)m_Gaps.GetByIndex(i) + 1, SeekOrigin.Begin);
						if (m_MyFile.ReadByte() != 0)
						{
							flag = false;
							break;
						}
						flag = true;
					}
				}
			}
			if (flag)
			{
				for (int j = 0; j < m_Gaps.Count; j++)
				{
					m_Gaps.SetByIndex(j, (uint)m_Gaps.GetByIndex(j) + 1);
				}
				SaveMet();
			}
		}

		private bool m_LoadMetEdonkeyOld(string metfile)
		{
			m_UnknownParameters = new ArrayList();
			FileStream fileStream;
			try
			{
				fileStream = File.OpenRead(metfile);
			}
			catch
			{
				if (metfile == m_CompleteNameMet)
				{
					CLog.Log(Constants.Log.Notify, "Load MET File Error. " + m_MetFile + ". File not found. Trying to recover from backup file.");
					return m_LoadMet(m_CompleteNameMet + ".backup");
				}
				return false;
			}
			BinaryReader binaryReader = new BinaryReader(fileStream);
			try
			{
				if (binaryReader.ReadByte() != 224 || binaryReader.ReadByte() != 2)
				{
					binaryReader.Close();
					fileStream.Close();
					if (metfile == m_CompleteNameMet)
					{
						CLog.Log(Constants.Log.Notify, "Load MET File Error. " + m_MetFile + ". Header not match. Trying to recover from backup file.");
						return m_LoadMet(m_CompleteNameMet + ".backup");
					}
					return false;
				}
				byte[] array = new byte[4];
				binaryReader.BaseStream.Seek(24L, SeekOrigin.Begin);
				array = binaryReader.ReadBytes(4);
				binaryReader.BaseStream.Seek(2L, SeekOrigin.Begin);
				if (array[0] == 0 && array[1] == 0 && array[2] == 2 && array[3] == 1)
				{
					ref DateTime fileDate = ref m_FileDate;
					fileDate = new DateTime((long)binaryReader.ReadUInt32() * 10000000L + 621355968000000000L);
					FileHash = binaryReader.ReadBytes(16);
					m_LoadMetParameters(binaryReader);
					if (binaryReader.BaseStream.Position < binaryReader.BaseStream.Length)
					{
						binaryReader.ReadByte();
						m_NumChunks = (ushort)CHash.GetChunksCount(m_FileSize);
						m_HashSet = new ArrayList(m_NumChunks);
						for (uint num = 0u; num < m_NumChunks; num++)
						{
							if (binaryReader.BaseStream.Position + 16 >= binaryReader.BaseStream.Length)
							{
								break;
							}
							byte[] array2 = new byte[16];
							array2 = binaryReader.ReadBytes(16);
							m_HashSet.Add(array2);
						}
						CHash.DoHashSetHash(m_HashSet);
					}
				}
				else
				{
					ref DateTime fileDate2 = ref m_FileDate;
					fileDate2 = new DateTime((long)binaryReader.ReadUInt32() * 10000000L + 621355968000000000L);
					FileHash = binaryReader.ReadBytes(16);
					m_FileFormat = Protocol.PartMet.eDonkeyOld;
					m_LoadMetParameters(binaryReader);
					m_NumChunks = (ushort)CHash.GetChunksCount(m_FileSize);
					m_HashSet = new ArrayList(m_NumChunks);
					m_CrumbsHashSet = new ArrayList((ushort)CHash.GetCrumbsCount(m_FileSize));
					if (binaryReader.PeekChar() >= 0)
					{
						if (m_NumChunks > 1 && binaryReader.ReadByte() == 1)
						{
							for (uint num2 = 0u; num2 != m_NumChunks; num2++)
							{
								m_HashSet.Add(binaryReader.ReadBytes(16));
							}
						}
						if (binaryReader.PeekChar() >= 0 && binaryReader.ReadByte() == 1)
						{
							for (uint num3 = 0u; num3 != CHash.GetCrumbsCount(m_FileSize); num3++)
							{
								m_CrumbsHashSet.Add(binaryReader.ReadBytes(8));
							}
						}
					}
				}
			}
			catch
			{
				binaryReader.Close();
				fileStream.Close();
				if (metfile == m_CompleteNameMet)
				{
					CLog.Log(Constants.Log.Notify, "Load MET File Error. " + m_MetFile + ". Error in data. Trying to recover from backup file.");
					return m_LoadMetEdonkeyOld(m_CompleteNameMet + ".backup");
				}
				return false;
			}
			binaryReader.Close();
			fileStream.Close();
			return true;
		}

		private bool m_LoadMet(string metfile)
		{
			m_UnknownParameters = new ArrayList();
			FileStream fileStream;
			try
			{
				fileStream = File.OpenRead(metfile);
			}
			catch
			{
				if (metfile == m_CompleteNameMet)
				{
					CLog.Log(Constants.Log.Notify, "Load MET File Error. " + m_MetFile + ". File not found. Trying to recover from backup file.");
					return m_LoadMet(m_CompleteNameMet + ".backup");
				}
				return false;
			}
			BinaryReader binaryReader = new BinaryReader(fileStream);
			try
			{
				if (binaryReader.ReadByte() != 224)
				{
					binaryReader.Close();
					fileStream.Close();
					if (metfile == m_CompleteNameMet)
					{
						CLog.Log(Constants.Log.Notify, "Load MET File Error. " + m_MetFile + ". Header not match. Trying to recover from backup file.");
						return m_LoadMet(m_CompleteNameMet + ".backup");
					}
					return false;
				}
				ref DateTime fileDate = ref m_FileDate;
				fileDate = new DateTime((long)binaryReader.ReadUInt32() * 10000000L + 621355968000000000L);
				FileHash = binaryReader.ReadBytes(16);
				m_NumChunks = binaryReader.ReadUInt16();
				m_HashSet = new ArrayList(m_NumChunks);
				for (uint num = 0u; num != m_NumChunks; num++)
				{
					m_HashSet.Add(binaryReader.ReadBytes(16));
				}
				m_LoadMetParameters(binaryReader);
				if (m_FileSize % 9728000 == 0)
				{
					m_NumChunks = (ushort)CHash.GetChunksCount(m_FileSize);
				}
			}
			catch
			{
				binaryReader.Close();
				fileStream.Close();
				if (metfile == m_CompleteNameMet)
				{
					if (m_LoadMetEdonkeyOld(m_CompleteNameMet))
					{
						return true;
					}
					CLog.Log(Constants.Log.Notify, "Load MET File Error. " + m_MetFile + ". Error in data. Trying to recover from backup file.");
					return m_LoadMet(m_CompleteNameMet + ".backup");
				}
				return false;
			}
			m_FileFormat = Protocol.PartMet.eMule;
			binaryReader.Close();
			fileStream.Close();
			return true;
		}

		private bool m_MetFileCorrect(string nameFile)
		{
			FileStream fileStream;
			try
			{
				fileStream = File.OpenRead(nameFile);
			}
			catch
			{
				return false;
			}
			BinaryReader binaryReader = new BinaryReader(fileStream);
			try
			{
				if (binaryReader.ReadByte() != 224)
				{
					binaryReader.Close();
					fileStream.Close();
					return false;
				}
			}
			catch
			{
				binaryReader.Close();
				fileStream.Close();
				return false;
			}
			binaryReader.Close();
			fileStream.Close();
			return true;
		}

		private void m_SaveParameters(BinaryWriter writer)
		{
			uint num = (uint)(7 + 2 * m_Gaps.Count);
			if (m_CorruptedChunks != null && m_CorruptedChunks.Count > 0)
			{
				num += (uint)m_CorruptedChunks.Count;
			}
			if (m_UnknownParameters != null)
			{
				num += (uint)m_UnknownParameters.Count;
			}
			if (m_MyRating > 0)
			{
				num++;
			}
			if (m_MyComment != null && m_MyComment != "")
			{
				num++;
			}
			if (m_CategoryID != 0)
			{
				num++;
			}
			if (m_MaxSources != 0)
			{
				num++;
			}
			writer.Write(num);
			new ParameterWriter(1, m_FileName, writer);
			new ParameterWriter(2, m_FileSize, writer);
			new ParameterWriter(19, (uint)m_DownPriority, writer);
			new ParameterWriter(23, (uint)m_UpPriority, writer);
			new ParameterWriter(20, (uint)m_FileStatus, writer);
			new ParameterWriter(8, m_Transferred, writer);
			new ParameterWriter(5, m_LastSeenComplete, writer);
			if (m_CategoryID != 0)
			{
				new ParameterWriter(83, m_CategoryID, writer);
			}
			if (m_MyRating > 0)
			{
				new ParameterWriter("lphantRating", m_MyRating, writer);
			}
			if (m_MyComment != null && m_MyComment != "")
			{
				new ParameterWriter("lphantComment", m_MyComment, writer);
			}
			if (m_CorruptedChunks != null)
			{
				foreach (object corruptedChunk in m_CorruptedChunks)
				{
					int value = (int)corruptedChunk;
					new ParameterWriter(112, (uint)value, writer);
				}
			}
			if (m_MaxSources != 0)
			{
				new ParameterWriter("lphantMaxSources", m_MaxSources, writer);
			}
			string text = "";
			string text2 = "";
			for (int i = 0; i != m_Gaps.Count; i++)
			{
				text = '\t' + i.ToString();
				text2 = '\n' + i.ToString();
				if (m_FileFormat == Protocol.PartMet.eMule)
				{
					for (int j = text.Length; j != 10; j++)
					{
						text += " ";
					}
					for (int k = text2.Length; k != 10; k++)
					{
						text2 += " ";
					}
				}
				new ParameterWriter(text, (uint)m_Gaps.GetKey(i), writer);
				new ParameterWriter(text2, (uint)m_Gaps.GetByIndex(i) + 1, writer);
			}
			if (m_UnknownParameters == null)
			{
				return;
			}
			foreach (CParameterReader unknownParameter in m_UnknownParameters)
			{
				new CParametersSaver(unknownParameter.type, unknownParameter.id, unknownParameter.nombreParam, unknownParameter.valorString, unknownParameter.valorNum, writer);
			}
		}

		private bool m_SaveMetEdonkeyOld()
		{
			lock (this)
			{
				FileStream fileStream;
				try
				{
					fileStream = File.Open(m_CompleteNameMet, FileMode.Create, FileAccess.Write, FileShare.None);
				}
				catch
				{
					return false;
				}
				BinaryWriter binaryWriter = new BinaryWriter(fileStream);
				binaryWriter.Write((byte)224);
				binaryWriter.Write((byte)2);
				try
				{
					m_FileDate = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
				}
				catch
				{
					return false;
				}
				binaryWriter.Write((uint)((m_FileDate.Ticks - 621355968000000000L) / 10000000));
				binaryWriter.Write(FileHash);
				m_SaveParameters(binaryWriter);
				if (m_HashSet != null && m_HashSet.Count > 1)
				{
					binaryWriter.Write((byte)1);
					for (int i = 0; i != m_HashSet.Count; i++)
					{
						binaryWriter.Write((byte[])m_HashSet[i]);
					}
				}
				if (m_CrumbsHashSet != null && m_CrumbsHashSet.Count > 0)
				{
					binaryWriter.Write((byte)1);
					for (int j = 0; j != m_CrumbsHashSet.Count; j++)
					{
						binaryWriter.Write((byte[])m_CrumbsHashSet[j]);
					}
				}
				else
				{
					binaryWriter.Write((byte)0);
				}
				binaryWriter.Flush();
				binaryWriter.Close();
				fileStream.Close();
				return true;
			}
		}

		public bool SaveMet()
		{
			if (m_FileFormat == Protocol.PartMet.eDonkeyOld)
			{
				return m_SaveMetEdonkeyOld();
			}
			lock (this)
			{
				FileStream fileStream;
				try
				{
					fileStream = File.Open(m_CompleteNameMet, FileMode.Create, FileAccess.Write, FileShare.None);
				}
				catch (Exception)
				{
					return false;
				}
				BinaryWriter binaryWriter = new BinaryWriter(fileStream);
				binaryWriter.Write((byte)224);
				try
				{
					m_FileDate = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
				}
				catch
				{
					return false;
				}
				m_FileDate = DateTime.Now;
				binaryWriter.Write((uint)((m_FileDate.Ticks - 621355968000000000L) / 10000000));
				binaryWriter.Write(FileHash);
				binaryWriter.Write((ushort)m_HashSet.Count);
				for (int i = 0; i != m_HashSet.Count; i++)
				{
					binaryWriter.Write((byte[])m_HashSet[i]);
				}
				m_SaveParameters(binaryWriter);
				binaryWriter.Flush();
				binaryWriter.Close();
				fileStream.Close();
				return true;
			}
		}

		public bool SaveMetBackup()
		{
			if (m_MetFileCorrect(m_CompleteNameMet))
			{
				File.Copy(m_CompleteNameMet, m_CompleteNameMet + ".backup", overwrite: true);
				return true;
			}
			return false;
		}

		private bool m_LoadChunkStatus()
		{
			m_ChunksStatus = new byte[m_NumChunks];
			for (int i = 0; i != m_ChunksStatus.Length; i++)
			{
				m_ChunksStatus[i] = 1;
				if (IsEmptyChunk(i))
				{
					m_ChunksStatus[i] = 0;
				}
				if (m_ChunkCompleted(i))
				{
					m_ChunksStatus[i] = 3;
					m_isEmpty = false;
				}
			}
			return true;
		}

		public bool IsEmptyChunk(int chunk_number)
		{
			uint start = (uint)(9728000uL * (ulong)chunk_number);
			uint num = (uint)(9728000L * (long)(chunk_number + 1) - 1);
			if (num >= m_FileSize)
			{
				num = m_FileSize - 1;
			}
			if (m_IsEmptyBlock(start, num))
			{
				return true;
			}
			return false;
		}

		private bool m_ChunkCompleted(int chunk_number)
		{
			uint start = (uint)(9728000uL * (ulong)chunk_number);
			uint num = (uint)((int)(9728000L * (long)(chunk_number + 1)) - 1);
			if (num > m_FileSize)
			{
				num = m_FileSize - 1;
			}
			if (m_isFilled(start, num))
			{
				return true;
			}
			return false;
		}

		private bool m_CheckCompleteChunk(uint start, uint end)
		{
			return m_CheckCompleteChunk(start, end, toComplete: true, null);
		}

		private bool m_CheckCompleteChunk(uint start, uint end, bool toComplete, ArrayList calculatedHashSet)
		{
			bool result = false;
			for (int i = (int)(start / 9728000); i <= (int)((end - 1) / 9728000); i++)
			{
				if (m_ChunkCompleted(i) || (m_CorruptedChunks != null && m_CorruptedChunks.Contains(i)))
				{
					uint num = (uint)(9728000uL * (ulong)i);
					uint num2 = (uint)((int)(9728000L * (long)(i + 1)) - 1);
					if (num2 >= m_FileSize)
					{
						num2 = m_FileSize - 1;
					}
					byte[] Hash = null;
					if (calculatedHashSet != null)
					{
						if (calculatedHashSet.Count > i)
						{
							Hash = (byte[])calculatedHashSet[i];
						}
					}
					else
					{
						byte[] chunk = ReadBlock(num, num2, m_CorruptedChunks != null && m_CorruptedChunks.Contains(i));
						Hash = CHash.HashChunk(chunk);
						chunk = null;
						GC.Collect();
					}
					byte[] Hash2 = null;
					if (m_HashSet.Count > i)
					{
						Hash2 = (byte[])m_HashSet[i];
					}
					if (Hash2 != null && CKernel.SameHash(ref Hash, ref Hash2))
					{
						if (m_CorruptedChunks != null && m_CorruptedChunks.Contains(i))
						{
							m_CorruptedChunks.Remove(i);
							m_FillGap(num, num2);
							CLog.Log(Constants.Log.Info, "ICH_SAVEDPART", i.ToString());
						}
						m_ChunksStatus[i] = 3;
						CLog.Log(Constants.Log.Verbose, "Chunk verified and completed " + i + " " + m_FileName);
						if (m_isEmpty)
						{
							m_isEmpty = false;
							CKernel.FilesList.EmptyFileToSharedFile(this);
						}
						else
						{
							m_isEmpty = false;
						}
						if (toComplete)
						{
							m_CheckCompleteFile();
						}
						result = true;
					}
					else
					{
						if (m_CorruptedChunks != null && m_CorruptedChunks.Contains(i) && (!m_CorruptedChunks.Contains(i) || !m_ChunkCompleted(i)))
						{
							continue;
						}
						if (CKernel.Preferences.GetBool("ICHEnabled"))
						{
							if (m_CorruptedChunks == null)
							{
								m_CorruptedChunks = new ArrayList();
							}
							if (!m_CorruptedChunks.Contains(i))
							{
								m_CorruptedChunks.Add(i);
							}
						}
						CLog.Log(Constants.Log.Info, "FIL_PARTCORRUPT", i, m_FileName);
						m_ChunksStatus[i] = 0;
						m_AddGap(num, num2);
						m_TryToRecoverCorruptedPartCCH(i);
					}
				}
				else if (m_ChunksStatus[i] == 2 && !RequestingBlocksInChunk(i))
				{
					m_ChunksStatus[i] = 1;
				}
			}
			return result;
		}

		private void m_TryToRecoverCorruptedPartCCH(int chunkNumber)
		{
			if (m_CrumbsHashSet == null || m_CrumbsHashSet.Count == 0)
			{
				return;
			}
			CLog.Log(Constants.Log.Verbose, "Trying to recover corrupted part with CCH " + m_FileName);
			uint num = (uint)(9728000uL * (ulong)chunkNumber);
			uint num2 = (uint)((int)(9728000L * (long)(chunkNumber + 1)) - 1);
			if (num2 >= m_FileSize)
			{
				num2 = m_FileSize - 1;
			}
			byte[] chunk = ReadBlock(num, num2, esCorrupto: true);
			ArrayList arrayList = CHash.HashCrumbsInChunk(chunk);
			if (arrayList.Count != 20 && num2 != m_FileSize - 1)
			{
				return;
			}
			int num3 = 0;
			for (uint num4 = 0u; num4 < arrayList.Count; num4++)
			{
				byte[] Hash = (byte[])arrayList[(int)num4];
				byte[] Hash2 = (byte[])m_CrumbsHashSet[(int)num4 + 20 * chunkNumber];
				if (CKernel.SameCrumb(ref Hash, ref Hash2))
				{
					CLog.Log(Constants.Log.Verbose, "Crumb " + num4 + " in chunk " + chunkNumber + " is OK");
					m_FillGap(num + num4 * 486400, num + (num4 + 1) * 486400 - 1);
					m_ChunksStatus[chunkNumber] = 1;
					num3++;
				}
				else
				{
					CLog.Log(Constants.Log.Verbose, "Crumb " + num4 + " in chunk " + chunkNumber + " is WRONG");
				}
			}
			if (num3 > 0)
			{
				CLog.Log(Constants.Log.Info, "CCH_RECOVER", new string[4]
				{
					(num3 * 475).ToString(),
					9500.ToString(),
					chunkNumber.ToString(),
					FileName
				});
			}
		}

		public bool RequestingBlocksInChunk(int chunkNumber)
		{
			uint num = (uint)(chunkNumber * 9728000);
			uint num2 = (uint)((chunkNumber + 1) * 9728000 - 1);
			for (int i = 0; i != m_RequestingBlocks.Count; i++)
			{
				if ((uint)m_RequestingBlocks.GetKey(i) <= num && (uint)m_RequestingBlocks.GetByIndex(i) >= num)
				{
					return true;
				}
				if ((uint)m_RequestingBlocks.GetKey(i) <= num2 && (uint)m_RequestingBlocks.GetByIndex(i) >= num2)
				{
					return true;
				}
				if ((uint)m_RequestingBlocks.GetKey(i) >= num && (uint)m_RequestingBlocks.GetByIndex(i) <= num2)
				{
					return true;
				}
			}
			return false;
		}

		private bool m_CheckCompleteFile()
		{
			lock (this)
			{
				if ((m_CompleteFileThread == null || !m_CompleteFileThread.IsAlive) && m_Gaps.Count == 0)
				{
					FileStatus = Protocol.FileState.Completing;
					m_CompleteFileThread = new Thread(m_ThreadCompleteFile);
					m_CompleteFileThread.Name = "Hash Complete File";
					m_CompleteFileThread.Start();
				}
			}
			return true;
		}

		private void m_ThreadCompleteFile()
		{
			CHash cHash = new CHash();
			while (m_isReadingFile || m_isWritingFile)
			{
				Thread.Sleep(500);
			}
			m_isWritingFile = true;
			byte[] Hash = cHash.DoFileHash(m_MyFile);
			m_isWritingFile = false;
			if (!CKernel.SameHash(ref Hash, ref FileHash))
			{
				FileStatus = Protocol.FileState.Ready;
				if (m_MyFile.Length > 0)
				{
					m_CheckCompleteChunk(0u, m_FileSize - 1, toComplete: false, cHash.HashSet);
				}
				if (m_Gaps.Count == 0)
				{
					m_Gaps.Add(0u, m_FileSize - 1);
					m_NumChunks = 0;
					m_ChunksStatus = new byte[m_NumChunks];
					for (int i = 0; i != m_ChunksStatus.Length; i++)
					{
						m_ChunksStatus[i] = 0;
					}
					m_HashSet = new ArrayList(m_NumChunks);
					CLog.Log(Constants.Log.Notify, "Corrupted file: " + m_FileName + ". Returning to download the complete file.");
				}
				else
				{
					CLog.Log(Constants.Log.Notify, "Corrupted file: " + m_FileName + ". Returning to download the corrupted chunks.");
				}
			}
			else
			{
				if (!m_CloseFileWrite())
				{
					return;
				}
				if (m_CategoryID != 0)
				{
					CCategory categoryByID = CKernel.CategoriesList.GetCategoryByID(m_CategoryID);
					if (categoryByID != null)
					{
						m_FileFolder = categoryByID.Folder;
					}
					if (categoryByID == null || m_FileFolder == null || m_FileFolder.Length == 0 || !Directory.Exists(m_FileFolder))
					{
						m_FileFolder = CKernel.Preferences.GetStringArray("SharedFolders")[0];
					}
				}
				else
				{
					m_FileFolder = CKernel.Preferences.GetStringArray("SharedFolders")[0];
				}
				if (!Directory.Exists(m_FileFolder))
				{
					Directory.CreateDirectory(m_FileFolder);
				}
				string fileName = m_FileName;
				fileName = fileName.Replace("|", "");
				fileName = fileName.Replace("\\", "");
				fileName = fileName.Replace("/", "");
				fileName = fileName.Replace(":", "");
				fileName = fileName.Replace("*", "");
				fileName = fileName.Replace("?", "");
				fileName = fileName.Replace("<", "");
				fileName = fileName.Replace(">", "");
				Regex regex = new Regex("^con$|^prn$|(^lpt[0-9]$)|(^com[0-9]$)|(^con\\.)|(^prn\\.)|(^lpt[0-9]\\.)|(^com[0-9]\\.)", RegexOptions.IgnoreCase);
				Match match = regex.Match(fileName);
				if (match.Success)
				{
					fileName = "_" + fileName;
				}
				if (m_FileFolder.Length + fileName.Length >= 260)
				{
					int num = 260 - (m_FileFolder.Length + 1);
					int num2 = fileName.LastIndexOf(".");
					fileName = ((num2 <= (uint)(fileName.Length - num)) ? fileName.Substring(0, num - 1) : (fileName.Substring(0, num2 - 1 - (fileName.Length - num)) + fileName.Substring(num2, fileName.Length - num2)));
				}
				string text = Path.Combine(m_FileFolder, fileName);
				int num3 = 0;
				while (File.Exists(text))
				{
					fileName = string.Concat("[" + num3 + "] ", fileName);
					if (m_FileFolder.Length + fileName.Length >= 260)
					{
						int num4 = 260 - (m_FileFolder.Length + 1);
						int num5 = fileName.LastIndexOf(".");
						fileName = ((num5 <= (uint)(fileName.Length - num4)) ? fileName.Substring(0, num4 - 1) : (fileName.Substring(0, num5 - 1 - (fileName.Length - num4)) + fileName.Substring(num5, fileName.Length - num5)));
					}
					text = Path.Combine(m_FileFolder, fileName);
					num3++;
				}
				FileName = fileName;
				try
				{
					File.Move(m_CompleteName, text);
					m_Completed = true;
					m_CompleteName = text;
					m_FileDetails.DiskFileName = m_CompleteName;
					m_FileDate = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
					CKernel.FilesList.SaveList("");
					CKernel.FilesList.CompleteFile(CKernel.HashToString(FileHash));
					File.Delete(m_CompleteNameMet);
					File.Delete(m_CompleteNameMet + ".backup");
				}
				catch (Exception)
				{
					CLog.Log(Constants.Log.Notify, "ERR1_COMPLETED", m_FileName);
				}
			}
		}

		public byte[] ReadBlock(uint in_inicio, uint in_fin, bool esCorrupto)
		{
			if (m_isFilled(in_inicio, in_fin) || esCorrupto)
			{
				byte[] array = new byte[in_fin - in_inicio + 1];
				lock (this)
				{
					if (m_OpenFileRead())
					{
						m_MyFile.Seek(in_inicio, SeekOrigin.Begin);
						m_MyFile.Read(array, 0, array.Length);
						m_CloseFile();
						return array;
					}
				}
			}
			return null;
		}

		public bool WriteBlock(uint start, uint end, byte[] content)
		{
			lock (this)
			{
				if (!m_RequestingBlocks.ContainsKey(start) && !m_IsEmptyBlock(start, end))
				{
					return true;
				}
				bool flag = false;
				if (m_IsEmptyBlock(start, end))
				{
					if (m_CanWrite())
					{
						while (m_isReadingFile || m_isWritingFile)
						{
							Thread.Sleep(500);
						}
						if (FileStatus == Protocol.FileState.Complete || FileStatus == Protocol.FileState.Completing)
						{
							return true;
						}
						m_isWritingFile = true;
						bool flag2 = false;
						while (!flag2)
						{
							try
							{
								m_MyFile.Lock(0L, m_FileSize - 1);
								flag2 = true;
							}
							catch (Exception)
							{
								Thread.Sleep(500);
							}
						}
						try
						{
							if (end >= (uint)m_MyFile.Length)
							{
								m_MyFile.SetLength((long)end + 1L);
							}
							m_MyFile.Seek(start, SeekOrigin.Begin);
							m_MyFile.Write(content, 0, (int)(end - start + 1));
							m_MyFile.Flush();
							content = null;
							m_FileDate = File.GetLastWriteTime(m_CompleteName).ToUniversalTime();
							m_Transferred += end - start + 1;
							m_isWritingFile = false;
							flag = true;
							m_FillGap(start, end);
							RemoveRequestedBlock(start, end);
						}
						catch (Exception ex2)
						{
							flag = false;
							m_isWritingFile = false;
							CLog.Log(Constants.Log.Notify, "DISK_FULL");
							CLog.Log(Constants.Log.Info, ex2.ToString());
						}
						m_MyFile.Unlock(0L, m_FileSize - 1);
						bool flag3 = false;
						if (flag)
						{
							flag3 = m_CheckCompleteChunk(start, end);
						}
						if (!m_Completed)
						{
							bool flag4 = SaveMet();
							if (!flag4)
							{
								CLog.Log(Constants.Log.Info, "Error saving met");
							}
							if (flag && flag4 && flag3)
							{
								SaveMetBackup();
							}
						}
					}
				}
				else
				{
					RemoveRequestedBlock(start, end);
					flag = true;
					CLog.Log(Constants.Log.Verbose, "[File] Sending to write writed block: " + start + " - " + end + " (" + m_FileName + ")");
				}
				return flag;
			}
		}

		private bool m_isFilled(uint start, uint end)
		{
			if (end < start || end >= m_FileSize)
			{
				return false;
			}
			if (m_Completed)
			{
				return true;
			}
			if (m_SomethingInGaps(start, end))
			{
				return false;
			}
			return true;
		}

		private bool m_IsEmptyBlock(uint start, uint end)
		{
			if (m_Completed)
			{
				return false;
			}
			if (end < start || end >= m_FileSize)
			{
				return false;
			}
			if (m_IsInGaps(start, end))
			{
				return true;
			}
			return false;
		}

		private bool m_SomethingInGaps(uint start, uint end)
		{
			if (m_Gaps != null)
			{
				for (int i = 0; i != m_Gaps.Count; i++)
				{
					if ((uint)m_Gaps.GetKey(i) > end)
					{
						return false;
					}
					if ((uint)m_Gaps.GetKey(i) >= start && (uint)m_Gaps.GetKey(i) <= end)
					{
						return true;
					}
					if ((uint)m_Gaps.GetByIndex(i) >= start && (uint)m_Gaps.GetByIndex(i) <= end)
					{
						return true;
					}
					if ((uint)m_Gaps.GetKey(i) <= start && (uint)m_Gaps.GetByIndex(i) >= end)
					{
						return true;
					}
				}
			}
			return false;
		}

		private bool m_IsInGaps(uint inicio, uint fin)
		{
			if (m_Gaps != null)
			{
				for (int i = 0; i != m_Gaps.Count; i++)
				{
					if ((uint)m_Gaps.GetKey(i) > inicio)
					{
						return false;
					}
					if ((uint)m_Gaps.GetKey(i) <= inicio && (uint)m_Gaps.GetByIndex(i) >= fin)
					{
						return true;
					}
					if ((uint)m_Gaps.GetKey(i) <= inicio && (uint)m_Gaps.GetByIndex(i) >= inicio && (uint)m_Gaps.GetByIndex(i) < fin)
					{
						inicio = (uint)m_Gaps.GetByIndex(i) + 1;
					}
				}
			}
			return false;
		}

		private bool m_FillGap(uint inicio, uint fin)
		{
			lock (this)
			{
				if (m_Gaps != null)
				{
					for (int i = 0; i < m_Gaps.Count; i++)
					{
						if ((uint)m_Gaps.GetKey(i) > inicio)
						{
							if ((uint)m_Gaps.GetKey(i) > fin)
							{
								return false;
							}
							inicio = (uint)m_Gaps.GetKey(i);
						}
						if ((uint)m_Gaps.GetKey(i) <= inicio && (uint)m_Gaps.GetByIndex(i) >= fin)
						{
							uint num = (uint)m_Gaps.GetKey(i);
							uint num2 = (uint)m_Gaps.GetByIndex(i);
							m_Gaps.Remove(m_Gaps.GetKey(i));
							i--;
							if (num < inicio)
							{
								m_Gaps.Add(num, inicio - 1);
								i++;
							}
							if (num2 > fin)
							{
								m_Gaps.Add(fin + 1, num2);
								i++;
							}
							return true;
						}
						if ((uint)m_Gaps.GetKey(i) <= inicio && (uint)m_Gaps.GetByIndex(i) >= inicio && (uint)m_Gaps.GetByIndex(i) < fin)
						{
							uint num = (uint)m_Gaps.GetKey(i);
							uint num2 = (uint)m_Gaps.GetByIndex(i);
							m_Gaps.Remove(m_Gaps.GetKey(i));
							i--;
							if (num < inicio)
							{
								m_Gaps.Add(num, inicio - 1);
								i++;
							}
							inicio = num2 + 1;
						}
					}
					return false;
				}
				return false;
			}
		}

		public bool GetNewBlock(ref uint start, ref uint end)
		{
			if (m_IsEmptyBlock(start, end))
			{
				if (BlockNotRequested(start, start))
				{
					AddRequestingBlock(start, end);
					for (int i = (int)(start / 9728000); i <= (int)((end - 1) / 9728000); i++)
					{
						uint inicio = (uint)(9728000uL * (ulong)i);
						uint fin = (uint)((int)(9728000L * (long)(i + 1)) - 1);
						if (AnythingToRequest(inicio, fin))
						{
							m_ChunksStatus[i] = 1;
						}
						else
						{
							m_ChunksStatus[i] = 2;
						}
					}
					return true;
				}
				return false;
			}
			if (m_isFilled(start, end))
			{
				return false;
			}
			for (int j = 0; j != m_Gaps.Count; j++)
			{
				if ((uint)m_Gaps.GetKey(j) >= end || (uint)m_Gaps.GetByIndex(j) <= start)
				{
					continue;
				}
				uint num = start;
				uint num2 = end;
				if ((uint)m_Gaps.GetKey(j) > start)
				{
					num = (uint)m_Gaps.GetKey(j);
				}
				if ((uint)m_Gaps.GetByIndex(j) < end)
				{
					num2 = (uint)m_Gaps.GetByIndex(j);
				}
				if (!BlockNotRequested(num, num2))
				{
					continue;
				}
				start = num;
				end = num2;
				AddRequestingBlock(start, end);
				for (int k = (int)(start / 9728000); k <= (int)((end - 1) / 9728000); k++)
				{
					uint inicio2 = (uint)(9728000uL * (ulong)k);
					uint fin2 = (uint)((int)(9728000L * (long)(k + 1)) - 1);
					if (AnythingToRequest(inicio2, fin2))
					{
						m_ChunksStatus[k] = 1;
					}
					else
					{
						m_ChunksStatus[k] = 2;
					}
				}
				return true;
			}
			return false;
		}

		public bool GetRequestingBlock(ref uint start, ref uint end, CFileBlock[] blocks)
		{
			if (m_RequestingBlocks == null)
			{
				return false;
			}
			bool result = false;
			try
			{
				for (int i = 0; i < m_RequestingBlocks.Count; i++)
				{
					uint num = (uint)m_RequestingBlocks.GetKey(i);
					uint num2 = (uint)m_RequestingBlocks.GetByIndex(i);
					if ((blocks[0] == null || num != blocks[0].start || num2 != blocks[0].end) && (blocks[1] == null || num != blocks[1].start || num2 != blocks[1].end) && (blocks[2] == null || num != blocks[2].start || num2 != blocks[2].end))
					{
						start = num;
						end = num2;
						result = true;
						Random random = new Random();
						if (random.Next(m_RequestingBlocks.Count - 1) <= 1)
						{
							break;
						}
					}
				}
			}
			catch
			{
				return false;
			}
			return result;
		}

		public bool GetNewBlockInChunk(uint chunk, ref uint start, ref uint end)
		{
			lock (this)
			{
				if (m_ChunksStatus[chunk] == 3)
				{
					return false;
				}
				if (m_ChunksStatus[chunk] == 0)
				{
					start = chunk * 9728000;
					end = start + 184320 - 1;
					if (end >= m_FileSize)
					{
						end = m_FileSize - 1;
						m_ChunksStatus[chunk] = 2;
					}
					else
					{
						m_ChunksStatus[chunk] = 1;
					}
					AddRequestingBlock(start, end);
					return true;
				}
				for (uint num = 0u; num <= 52; num++)
				{
					uint num2 = 9728000 * chunk + num * 184320;
					uint num3 = 9728000 * chunk + (num + 1) * 184320 - 1;
					if (num3 >= m_FileSize)
					{
						num3 = m_FileSize - 1;
					}
					if (num3 >= 9728000 * (chunk + 1))
					{
						num3 = 9728000 * (chunk + 1) - 1;
					}
					if (num2 >= m_FileSize)
					{
						return false;
					}
					while (num2 <= num3 && !m_IsEmptyBlock(num2, num3))
					{
						if (m_isFilled(num2, num3))
						{
							num2 = num3 + 1;
							continue;
						}
						bool flag = false;
						for (int i = 0; i != m_Gaps.Count; i++)
						{
							if ((uint)m_Gaps.GetKey(i) >= num2 && (uint)m_Gaps.GetKey(i) <= num3)
							{
								flag = true;
								num2 = (uint)m_Gaps.GetKey(i);
								if (num3 >= (uint)m_Gaps.GetByIndex(i))
								{
									num3 = (uint)m_Gaps.GetByIndex(i);
								}
								break;
							}
							if ((uint)m_Gaps.GetByIndex(i) >= num2 && (uint)m_Gaps.GetByIndex(i) <= num3)
							{
								flag = true;
								num3 = (uint)m_Gaps.GetByIndex(i);
								break;
							}
						}
						if (!flag)
						{
							num2 = num3 + 1;
						}
					}
					if (num2 <= num3 && BlockNotRequested(num2, num3))
					{
						start = num2;
						end = num3;
						AddRequestingBlock(start, end);
						bool flag2 = true;
						uint num4 = 9728000 * (chunk + 1) - 1;
						if (num3 >= m_FileSize)
						{
							num3 = m_FileSize - 1;
						}
						uint num5 = 9728000 * chunk;
						if (num5 < num2 && AnythingToRequest(num5, num2 - 1))
						{
							flag2 = false;
						}
						if (num4 > num3 && AnythingToRequest(num3 + 1, num4))
						{
							flag2 = false;
						}
						if (flag2)
						{
							m_ChunksStatus[chunk] = 2;
						}
						else
						{
							m_ChunksStatus[chunk] = 1;
						}
						return true;
					}
				}
			}
			return false;
		}

		public bool RemainingToAskInChunk(int chunk_number)
		{
			uint inicio = (uint)(9728000uL * (ulong)chunk_number);
			uint num = (uint)(9728000L * (long)(chunk_number + 1) - 1);
			if (num >= m_FileSize)
			{
				num = m_FileSize - 1;
			}
			if (AnythingToRequest(inicio, num))
			{
				return true;
			}
			return false;
		}

		public bool AnythingToRequest(uint inicio, uint fin)
		{
			for (int i = 0; i != m_RequestingBlocks.Count; i++)
			{
				if ((uint)m_RequestingBlocks.GetKey(i) > fin)
				{
					return m_SomethingInGaps(inicio, fin);
				}
				if (inicio < (uint)m_RequestingBlocks.GetKey(i) && m_SomethingInGaps(inicio, (uint)m_RequestingBlocks.GetKey(i) - 1))
				{
					return true;
				}
				if ((uint)m_RequestingBlocks.GetByIndex(i) >= inicio && fin > (uint)m_RequestingBlocks.GetByIndex(i))
				{
					inicio = (uint)m_RequestingBlocks.GetByIndex(i) + 1;
				}
				if (fin <= (uint)m_RequestingBlocks.GetByIndex(i))
				{
					return false;
				}
			}
			return m_SomethingInGaps(inicio, fin);
		}

		public bool AddRequestingBlock(uint start, uint end)
		{
			m_RequestingBlocks.Add(start, end);
			return true;
		}

		public bool RemoveRequestedBlock(uint start, uint end)
		{
			lock (this)
			{
				if (!m_RequestingBlocks.ContainsKey(start))
				{
					return true;
				}
				m_RequestingBlocks.Remove(start);
				for (uint num = start / 9728000; num <= end / 9728000; num++)
				{
					if (IsEmptyChunk((int)num))
					{
						if (!RequestingBlocksInChunk((int)num))
						{
							m_ChunksStatus[num] = 0;
						}
						else
						{
							m_ChunksStatus[num] = 1;
						}
					}
					else if (AnythingToRequest(num * 9728000, (num + 1) * 9728000 - 1))
					{
						m_ChunksStatus[num] = 1;
					}
				}
				return true;
			}
		}

		public bool BlockNotRequested(uint inicio, uint fin)
		{
			if (m_RequestingBlocks.ContainsKey(inicio))
			{
				return false;
			}
			return true;
		}

		public void CloseFile()
		{
			m_CloseFileWrite();
		}

		public void CancelFile()
		{
			m_CloseFileWrite();
			try
			{
				File.Delete(m_CompleteNameMet);
				File.Delete(m_CompleteNameMet + ".backup");
				string directoryName = Path.GetDirectoryName(m_CompleteNameMet);
				File.Delete(Path.Combine(directoryName, m_PartFileName));
			}
			catch
			{
			}
		}

		public bool CrumbsHashSetNeeded()
		{
			if (m_CrumbsHashSet != null)
			{
				return m_CrumbsHashSet.Count == 0;
			}
			return true;
		}

		public bool HashSetNeeded()
		{
			if (m_NumChunks == 0)
			{
				if (CHash.GetBadChunksCount(m_FileSize) == 1)
				{
					if (HashSet == null || HashSet.Count == 0)
					{
						ArrayList arrayList = new ArrayList();
						arrayList.Add(FileHash);
						HashSet = arrayList;
					}
					return false;
				}
				return true;
			}
			return false;
		}

		private bool m_OpenFileRead()
		{
			lock (this)
			{
				while (m_isReadingFile || m_isWritingFile)
				{
					Thread.Sleep(2000);
				}
				m_isReadingFile = true;
				if (!m_LoadedFile && !m_ReadingReady)
				{
					try
					{
						m_MyFile = new FileStream(m_CompleteName, FileMode.Open, FileAccess.Read, FileShare.Read);
						m_ReadingReady = true;
						return true;
					}
					catch (FileNotFoundException)
					{
						m_ReadingReady = false;
						m_isReadingFile = false;
					}
					catch (Exception)
					{
						m_ReadingReady = false;
						m_isReadingFile = false;
					}
				}
			}
			return true;
		}

		private bool m_CreateWriteFile()
		{
			lock (this)
			{
				if (!m_LoadedFile && !m_Completed)
				{
					try
					{
						m_MyFile = new FileStream(m_CompleteName, FileMode.Create, FileAccess.ReadWrite, FileShare.Read);
						m_LoadedFile = true;
						return true;
					}
					catch (FileNotFoundException)
					{
						m_LoadedFile = false;
					}
					catch (Exception)
					{
						m_LoadedFile = false;
					}
				}
			}
			return false;
		}

		private bool m_CloseFileWrite()
		{
			lock (this)
			{
				if (m_LoadedFile && !m_Completed)
				{
					while (m_isReadingFile || m_isWritingFile)
					{
						Thread.Sleep(2000);
					}
					m_MyFile.Close();
					m_LoadedFile = false;
					return true;
				}
			}
			return false;
		}

		private bool m_OpenFileWrite()
		{
			lock (this)
			{
				if (!m_LoadedFile && !m_Completed)
				{
					try
					{
						m_MyFile = new FileStream(m_CompleteName, FileMode.Open, FileAccess.ReadWrite, FileShare.Read);
						m_LoadedFile = true;
						return true;
					}
					catch (FileNotFoundException)
					{
						m_LoadedFile = false;
					}
					catch (Exception)
					{
						m_LoadedFile = false;
					}
				}
			}
			return false;
		}

		private bool m_CanWrite()
		{
			if (m_Completed)
			{
				return false;
			}
			if (!m_LoadedFile)
			{
				return false;
			}
			if (m_MyFile.CanWrite)
			{
				return true;
			}
			return false;
		}

		private bool m_CloseFile()
		{
			lock (this)
			{
				if (m_ReadingReady)
				{
					try
					{
						m_MyFile.Close();
						m_MyFile = null;
						m_isReadingFile = false;
						m_ReadingReady = false;
						return true;
					}
					catch (Exception)
					{
					}
				}
				m_isReadingFile = false;
			}
			return false;
		}

		public uint GetRemainingBytes()
		{
			if (m_Gaps == null)
			{
				return 0u;
			}
			uint num = 0u;
			for (int i = 0; i != m_Gaps.Count; i++)
			{
				num += (uint)m_Gaps.GetByIndex(i) - (uint)m_Gaps.GetKey(i) + 1;
			}
			return num;
		}
	}
	[Serializable]
	public struct sFileDetails
	{
		public string FileName;

		public string DiskFileName;

		public byte Type;

		public Hashtable ListDetails;
	}
	internal class CFileDetails
	{
		private bool m_Loaded;

		private sFileDetails m_Details;

		public sFileDetails Details
		{
			get
			{
				if (!m_Loaded)
				{
					m_GetInfo();
				}
				return m_Details;
			}
		}

		public string FileName
		{
			get
			{
				return m_Details.FileName;
			}
			set
			{
				m_Details.FileName = value;
			}
		}

		public string DiskFileName
		{
			get
			{
				return m_Details.DiskFileName;
			}
			set
			{
				m_Details.DiskFileName = value;
			}
		}

		public CFileDetails()
		{
			m_Loaded = false;
			m_Details.ListDetails = new Hashtable();
		}

		public CFileDetails(string diskFileName, string fileName)
		{
			m_Loaded = false;
			m_Details.DiskFileName = diskFileName;
			m_Details.FileName = fileName;
			m_Details.ListDetails = new Hashtable();
		}

		public CFileDetails(string diskFileName)
		{
			m_Loaded = false;
			m_Details.DiskFileName = diskFileName;
			m_Details.ListDetails = new Hashtable();
		}

		private bool m_GetInfo()
		{
			m_Loaded = false;
			string fileName = m_Details.FileName;
			string diskFileName = m_Details.DiskFileName;
			FileStream fileStream;
			try
			{
				fileStream = new FileStream(diskFileName, FileMode.Open, FileAccess.Read, FileShare.ReadWrite);
			}
			catch
			{
				m_Loaded = false;
				return m_Loaded;
			}
			if (!m_Loaded)
			{
				m_Loaded = m_AviInfo(fileStream);
			}
			fileStream.Close();
			return m_Loaded;
		}

		private string m_BitsToString(int bits)
		{
			return bits.ToString();
		}

		private string m_SecsToString(int secs)
		{
			return new TimeSpan(0, 0, secs).ToString();
		}

		private bool m_AviInfo(FileStream knownfile)
		{
			try
			{
				if (m_Details.ListDetails.ContainsKey(Constants.Avi.Size))
				{
					return true;
				}
				BinaryReader binaryReader = new BinaryReader(knownfile);
				knownfile.Position = 8L;
				string text = new string(binaryReader.ReadChars(3));
				if (text == "AVI")
				{
					m_Details.Type = 1;
					knownfile.Position = 4L;
					int num = binaryReader.ReadInt32();
					m_Details.ListDetails.Add(Constants.Avi.Size, m_BitsToString(num));
					knownfile.Position = 28L;
					int num2 = binaryReader.ReadInt32();
					int num3 = 32;
					int num4 = num3 + num2 + 20;
					knownfile.Position = num3;
					int num5 = binaryReader.ReadInt32();
					knownfile.Position = num3 + 16;
					int num6 = binaryReader.ReadInt32();
					double num7 = 1000000.0 / (double)num5;
					m_Details.ListDetails.Add(Constants.Avi.VFps, num7 + " fps");
					int num8 = (int)((double)num6 / num7);
					m_Details.ListDetails.Add(Constants.Avi.Length, m_SecsToString(num8));
					knownfile.Position = num3 + 32;
					int num9 = binaryReader.ReadInt32();
					m_Details.ListDetails.Add(Constants.Avi.Width, num9 + " pxs");
					knownfile.Position = num3 + 36;
					int num10 = binaryReader.ReadInt32();
					m_Details.ListDetails.Add(Constants.Avi.Height, num10 + " pxs");
					knownfile.Position = num4 + 4;
					string text2 = new string(binaryReader.ReadChars(4));
					switch (text2)
					{
					case "div3":
						text2 = "DivX MPEG-4 v3";
						break;
					case "div4":
						text2 = "DivX MPEG-4 v4";
						break;
					case "divx":
						text2 = "DivX 4/5";
						break;
					case "div2":
						text2 = "MS MPEG-4 v2";
						break;
					case "mp43":
						text2 = "Microcrap MPEG-4 v3";
						break;
					case "mp42":
						text2 = "Microcrap MPEG-4 v2";
						break;
					}
					m_Details.ListDetails.Add(Constants.Avi.VCodec, text2);
					knownfile.Position = num3 + num2 + 4;
					int num11 = binaryReader.ReadInt32();
					int num12 = num4 + num11 + 8;
					knownfile.Position = num12 - 4;
					int num13 = binaryReader.ReadInt32();
					knownfile.Position = num12 + num13 + 8;
					int num14 = binaryReader.ReadInt16();
					m_Details.ListDetails.Add(Constants.Avi.ACodec, num14 switch
					{
						0 => "Unknown", 
						1 => "PCM", 
						2 => "ADPCM", 
						3 => "IEEE_FLOAT", 
						4 => "VSELP", 
						5 => "IBM_CVSD", 
						6 => "ALAW", 
						7 => "MULAW", 
						8 => "DTS", 
						9 => "DRM", 
						16 => "OKI_ADPCM", 
						17 => "DVI_ADPCM", 
						18 => "MEDIASPACE_ADPCM", 
						19 => "SIERRA_ADPCM", 
						20 => "G723_ADPCM", 
						21 => "DIGISTD", 
						22 => "DIGIFIX", 
						23 => "DIALOGIC_OKI_ADPCM", 
						24 => "MEDIAVISION_ADPCM", 
						25 => "CU_CODEC", 
						32 => "YAMAHA_ADPCM", 
						33 => "SONARC", 
						34 => "DSPGROUP_TRUESPEECH", 
						35 => "ECHOSC1", 
						36 => "AUDIOFILE_AF36", 
						37 => "APTX", 
						38 => "AUDIOFILE_AF10", 
						39 => "PROSODY_1612", 
						40 => "LRC", 
						48 => "DOLBY_AC2", 
						49 => "GSM610", 
						50 => "MSNAUDIO", 
						51 => "ANTEX_ADPCME", 
						52 => "CONTROL_RES_VQLPC", 
						53 => "DIGIREAL", 
						54 => "DIGIADPCM", 
						55 => "CONTROL_RES_CR10", 
						56 => "NMS_VBXADPCM", 
						57 => "CS_IMAADPCM", 
						58 => "ECHOSC3", 
						59 => "ROCKWELL_ADPCM", 
						60 => "ROCKWELL_DIGITALK", 
						61 => "XEBEC", 
						64 => "G721_ADPCM", 
						65 => "G728_CELP", 
						66 => "MSG723", 
						80 => "MPEG", 
						82 => "RT24", 
						83 => "PAC", 
						85 => "MPEG Layer 3", 
						89 => "LUCENT_G723", 
						96 => "CIRRUS", 
						97 => "ESPCM", 
						98 => "VOXWARE", 
						99 => "CANOPUS_ATRAC", 
						100 => "G726_ADPCM", 
						101 => "G722_ADPCM", 
						103 => "DSAT_DISPLAY", 
						105 => "VOXWARE_BYTE_ALIGNED", 
						112 => "VOXWARE_AC8", 
						113 => "VOXWARE_AC10", 
						114 => "VOXWARE_AC16", 
						115 => "VOXWARE_AC20", 
						116 => "VOXWARE_RT24", 
						117 => "VOXWARE_RT29", 
						118 => "VOXWARE_RT29HW", 
						119 => "VOXWARE_VR12", 
						120 => "VOXWARE_VR18", 
						121 => "VOXWARE_TQ40", 
						128 => "SOFTSOUND", 
						129 => "VOXWARE_TQ60", 
						130 => "MSRT24", 
						131 => "G729A", 
						132 => "MVI_MVI2", 
						133 => "DF_G726", 
						134 => "DF_GSM610", 
						136 => "ISIAUDIO", 
						137 => "ONLIVE", 
						145 => "SBC24", 
						146 => "DOLBY_AC3_SPDIF", 
						147 => "MEDIASONIC_G723", 
						148 => "PROSODY_8KBPS", 
						151 => "ZYXEL_ADPCM", 
						152 => "PHILIPS_LPCBB", 
						153 => "PACKED", 
						160 => "MALDEN_PHONYTALK", 
						256 => "RHETOREX_ADPCM", 
						257 => "IRAT", 
						273 => "VIVO_G723", 
						274 => "VIVO_SIREN", 
						291 => "DIGITAL_G723", 
						293 => "SANYO_LD_ADPCM", 
						304 => "SIPROLAB_ACEPLNET", 
						305 => "SIPROLAB_ACELP4800", 
						306 => "SIPROLAB_ACELP8V3", 
						307 => "SIPROLAB_G729", 
						308 => "SIPROLAB_G729A", 
						309 => "SIPROLAB_KELVIN", 
						320 => "G726ADPCM", 
						336 => "QUALCOMM_PUREVOICE", 
						337 => "QUALCOMM_HALFRATE", 
						341 => "TUBGSM", 
						352 => "MSAUDIO1", 
						368 => "UNISYS_NAP_ADPCM", 
						369 => "UNISYS_NAP_ULAW", 
						370 => "UNISYS_NAP_ALAW", 
						371 => "UNISYS_NAP_16K", 
						512 => "CREATIVE_ADPCM", 
						514 => "CREATIVE_FASTSPEECH8", 
						515 => "CREATIVE_FASTSPEECH10", 
						528 => "UHER_ADPCM", 
						544 => "QUARTERDECK", 
						560 => "ILINK_VC", 
						576 => "RAW_SPORT", 
						577 => "ESST_AC3", 
						592 => "IPI_HSX", 
						593 => "IPI_RPELP", 
						608 => "CS2", 
						624 => "SONY_SCX", 
						768 => "FM_TOWNS_SND", 
						1024 => "BTV_DIGITAL", 
						1025 => "IMC", 
						1104 => "QDESIGN_MUSIC", 
						1664 => "VME_VMPCM", 
						1665 => "TPC", 
						4096 => "OLIGSM", 
						4097 => "OLIADPCM", 
						4098 => "OLICELP", 
						4099 => "OLISBC", 
						4100 => "OLIOPR", 
						4352 => "LH_CODEC", 
						5120 => "NORRIS", 
						5376 => "SOUNDSPACE_MUSICOMPRESS", 
						353 => "DivX Audio", 
						8192 => "AC3-Digital", 
						_ => "Unknown", 
					});
					knownfile.Position = num12 + 2 + num13 + 8;
					int num15 = binaryReader.ReadInt16();
					string value = num15 switch
					{
						1 => "1 (mono)", 
						2 => "2 (stereo)", 
						5 => "5.1 (surround)", 
						_ => num15.ToString(), 
					};
					m_Details.ListDetails.Add(Constants.Avi.AChannel, value);
					knownfile.Position = num12 + 4 + num13 + 8;
					string text3 = binaryReader.ReadInt32().ToString();
					m_Details.ListDetails.Add(Constants.Avi.ASampleRate, text3 + " Hz");
					knownfile.Position = num12 + 8 + num13 + 8;
					int num16 = binaryReader.ReadInt32();
					m_Details.ListDetails.Add(Constants.Avi.ABitrate, num16 + " Kbps");
					string text4 = ((uint)((num / num8 - num16) / 128)).ToString();
					m_Details.ListDetails.Add(Constants.Avi.VBitrate, text4 + " Kbps");
					return true;
				}
				return false;
			}
			catch (Exception)
			{
				return false;
			}
		}
	}
	internal class CElement
	{
		public CFile File;

		public CSourcesList SourcesList;

		public CedonkeyComments Comments;

		public CFileStatistics Statistics;
	}
	internal class CKnownFileAttributes
	{
		public string FileName;

		public DateTime Date;

		public uint Size;

		public Constants.Priority Priority;

		public byte Permisions;

		public ArrayList HashSet;

		public byte[] FileHash;

		public string Comment;

		public byte Rating;
	}
	internal class CFilesList
	{
		private ArrayList m_FileList;

		private float m_GlobalDownSpeed;

		private uint m_TotalSources;

		private Hashtable m_KnownMetList;

		private Thread m_FileListThread;

		private CHash m_EdonkeyHash;

		private int m_relayAdjust;

		private int m_OSigInterval;

		private bool m_IncompleteLoaded;

		public CElement this[byte[] key]
		{
			get
			{
				try
				{
					CElement result = null;
					lock (m_FileList.SyncRoot)
					{
						foreach (CElement file in m_FileList)
						{
							if (CKernel.SameHash(ref key, ref file.File.FileHash))
							{
								result = file;
								break;
							}
						}
					}
					return result;
				}
				catch
				{
					return null;
				}
			}
		}

		public CElement this[int index] => (CElement)m_FileList[index];

		public int Count => m_FileList.Count;

		public ArrayList Values => m_FileList;

		public float GlobalDownSpeed => m_GlobalDownSpeed;

		public uint TotalSources => m_TotalSources;

		public CFilesList()
		{
			m_relayAdjust = 5;
			m_FileList = ArrayList.Synchronized(new ArrayList());
			m_FileListThread = new Thread(m_ProcessFiles);
			m_FileListThread.Name = "FilesThread";
			m_FileListThread.Start();
			m_IncompleteLoaded = false;
			m_OSigInterval = 0;
		}

		public bool SaveList(string filefullpath)
		{
			int num = 0;
			if (filefullpath.Length == 0)
			{
				filefullpath = Path.Combine(CKernel.DllDirectory, "known.met");
			}
			if (m_KnownMetList == null || (m_KnownMetList != null && m_KnownMetList.Count == 0))
			{
				m_LoadKnownFiles("", showErrorMessage: false);
			}
			FileStream fileStream;
			try
			{
				fileStream = File.Open(filefullpath, FileMode.Create, FileAccess.Write, FileShare.None);
			}
			catch
			{
				return false;
			}
			BinaryWriter binaryWriter = new BinaryWriter(fileStream);
			binaryWriter.Write((byte)14);
			binaryWriter.Write(Count);
			if (m_KnownMetList != null)
			{
				foreach (CKnownFileAttributes value in m_KnownMetList.Values)
				{
					if (value.FileHash != null && this[value.FileHash] == null)
					{
						num++;
						binaryWriter.Write((uint)((value.Date.Ticks - 621355968000000000L) / 10000000));
						binaryWriter.Write(value.FileHash);
						binaryWriter.Write((ushort)value.HashSet.Count);
						for (int i = 0; i != value.HashSet.Count; i++)
						{
							binaryWriter.Write((byte[])value.HashSet[i]);
						}
						uint num2 = 4u;
						if (value.Rating > 0)
						{
							num2++;
						}
						if (value.Comment != null && value.Comment != "")
						{
							num2++;
						}
						binaryWriter.Write(num2);
						new ParameterWriter(1, value.FileName, binaryWriter);
						new ParameterWriter(2, value.Size, binaryWriter);
						new ParameterWriter(19, (uint)value.Priority, binaryWriter);
						new ParameterWriter(22, 0u, binaryWriter);
						if (value.Rating > 0)
						{
							new ParameterWriter(81, value.Rating, binaryWriter);
						}
						if (value.Comment != null && value.Comment != "")
						{
							new ParameterWriter(80, value.Comment, binaryWriter);
						}
					}
				}
				m_KnownMetList.Clear();
			}
			foreach (CElement value2 in Values)
			{
				if (value2.File.FileHash != null && value2.File.Completed)
				{
					num++;
					binaryWriter.Write((uint)((value2.File.FileDate.Ticks - 621355968000000000L) / 10000000));
					binaryWriter.Write(value2.File.FileHash);
					binaryWriter.Write((ushort)value2.File.HashSet.Count);
					for (int j = 0; j != value2.File.HashSet.Count; j++)
					{
						binaryWriter.Write((byte[])value2.File.HashSet[j]);
					}
					uint num3 = 4u;
					if (value2.File.Rating > 0)
					{
						num3++;
					}
					if (value2.File.Comment != null && value2.File.Comment != "")
					{
						num3++;
					}
					binaryWriter.Write(num3);
					new ParameterWriter(1, value2.File.FileName, binaryWriter);
					new ParameterWriter(2, value2.File.FileSize, binaryWriter);
					new ParameterWriter(19, (uint)value2.File.UpPriority, binaryWriter);
					new ParameterWriter(22, 0u, binaryWriter);
					if (value2.File.Rating > 0)
					{
						new ParameterWriter(81, value2.File.Rating, binaryWriter);
					}
					if (value2.File.Comment != null && value2.File.Comment != "")
					{
						new ParameterWriter(80, value2.File.Comment, binaryWriter);
					}
				}
			}
			binaryWriter.Seek(1, SeekOrigin.Begin);
			binaryWriter.Write(num);
			binaryWriter.Close();
			fileStream.Close();
			return true;
		}

		private bool m_LoadKnownFiles(string filefullpath, bool showErrorMessage)
		{
			FileStream fileStream = null;
			BinaryReader binaryReader = null;
			if (filefullpath.Length == 0)
			{
				filefullpath = Path.Combine(CKernel.DllDirectory, "known.met");
			}
			try
			{
				fileStream = File.OpenRead(filefullpath);
				binaryReader = new BinaryReader(fileStream);
				if (!Enum.IsDefined(typeof(Protocol.KnownMet), binaryReader.ReadByte()))
				{
					binaryReader.Close();
					fileStream.Close();
					CLog.Log(Constants.Log.Notify, "KNWMET_INVALID");
					return false;
				}
				int num = binaryReader.ReadInt32();
				m_KnownMetList = new Hashtable(num);
				for (uint num2 = 0u; num2 != num; num2++)
				{
					CKnownFileAttributes cKnownFileAttributes = new CKnownFileAttributes();
					ref DateTime date = ref cKnownFileAttributes.Date;
					date = new DateTime((long)binaryReader.ReadUInt32() * 10000000L + 621355968000000000L);
					cKnownFileAttributes.FileHash = binaryReader.ReadBytes(16);
					ushort num3 = binaryReader.ReadUInt16();
					cKnownFileAttributes.HashSet = new ArrayList(num3);
					for (uint num4 = 0u; num4 != num3; num4++)
					{
						cKnownFileAttributes.HashSet.Add(binaryReader.ReadBytes(16));
					}
					uint num5 = binaryReader.ReadUInt32();
					for (uint num6 = 0u; num6 != num5; num6++)
					{
						CParameterReader cParameterReader = new CParameterReader(binaryReader);
						switch ((Protocol.FileTag)cParameterReader.id)
						{
						case Protocol.FileTag.Name:
							cKnownFileAttributes.FileName = cParameterReader.valorString;
							break;
						case Protocol.FileTag.Size:
							cKnownFileAttributes.Size = cParameterReader.valorNum;
							break;
						case Protocol.FileTag.Priority:
							cKnownFileAttributes.Priority = (Constants.Priority)cParameterReader.valorNum;
							break;
						case Protocol.FileTag.Permissions:
							cKnownFileAttributes.Permisions = (byte)cParameterReader.valorNum;
							break;
						case Protocol.FileTag.Comment:
							cKnownFileAttributes.Comment = cParameterReader.valorString;
							break;
						case Protocol.FileTag.Rating:
							cKnownFileAttributes.Rating = (byte)cParameterReader.valorNum;
							break;
						}
					}
					if (!m_KnownMetList.ContainsKey(cKnownFileAttributes.FileName + cKnownFileAttributes.Date.Ticks / 10000000))
					{
						m_KnownMetList.Add(cKnownFileAttributes.FileName + cKnownFileAttributes.Date.Ticks / 10000000, cKnownFileAttributes);
					}
				}
				binaryReader.Close();
				fileStream.Close();
				return true;
			}
			catch (Exception)
			{
				if (showErrorMessage)
				{
					CLog.Log(Constants.Log.Notify, "Can not load known.met, hashing shared files");
				}
				try
				{
					binaryReader?.Close();
					fileStream?.Close();
				}
				catch
				{
				}
				return false;
			}
		}

		private CKnownFileAttributes m_IsKnown(string name, DateTime date)
		{
			if (m_KnownMetList == null || m_KnownMetList.Count == 0)
			{
				return null;
			}
			CKnownFileAttributes cKnownFileAttributes = (CKnownFileAttributes)m_KnownMetList[name + date.Ticks / 10000000];
			if (cKnownFileAttributes != null)
			{
				return cKnownFileAttributes;
			}
			return null;
		}

		public void RemoveSharedFileIfNotExists(byte[] fileHash)
		{
			CElement cElement = this[fileHash];
			if (cElement == null || cElement.File == null || !cElement.File.Completed || File.Exists(cElement.File.CompleteName))
			{
				return;
			}
			m_FileList.Remove(cElement);
			ArrayList arrayList = null;
			foreach (CClient item in CKernel.Queue.List)
			{
				if (item.UploadElement == cElement)
				{
					if (arrayList == null)
					{
						arrayList = new ArrayList();
					}
					arrayList.Add(item);
				}
			}
			if (arrayList == null)
			{
				return;
			}
			foreach (CClient item2 in arrayList)
			{
				CKernel.Queue.List.Remove(item2);
				CKernel.ClientsList.IsClientNeeded(item2);
			}
		}

		private void m_ClearDeletedFiles()
		{
			ArrayList arrayList = null;
			string text = string.Join(":", CKernel.Preferences.GetStringArray("SharedFolders")) + ":";
			lock (m_FileList.SyncRoot)
			{
				foreach (CElement file in m_FileList)
				{
					string completeName = file.File.CompleteName;
					if (file.File.Completed && (!File.Exists(completeName) || text.IndexOf(Path.GetDirectoryName(completeName) + ":") == -1))
					{
						if (arrayList == null)
						{
							arrayList = new ArrayList();
						}
						arrayList.Add(file);
					}
				}
			}
			if (arrayList == null)
			{
				return;
			}
			foreach (CElement item in arrayList)
			{
				m_FileList.Remove(item);
				CKernel.RemovedSharedFile(item);
			}
		}

		private bool m_LoadFilesFromFolder(string folder)
		{
			if (!Directory.Exists(folder))
			{
				return false;
			}
			string[] files = Directory.GetFiles(folder);
			if (m_EdonkeyHash == null)
			{
				m_EdonkeyHash = new CHash();
			}
			string[] array = files;
			foreach (string text in array)
			{
				try
				{
					FileInfo fileInfo = new FileInfo(text);
					if (fileInfo.Length == 0 || (fileInfo.Attributes & (FileAttributes.Hidden | FileAttributes.System)) != FileAttributes.None)
					{
						continue;
					}
					goto IL_0060;
				}
				catch
				{
				}
				continue;
				IL_0060:
				DateTime date = File.GetLastWriteTime(text).ToUniversalTime();
				string fileName = Path.GetFileName(text);
				CKnownFileAttributes cKnownFileAttributes;
				if ((cKnownFileAttributes = m_IsKnown(fileName, date)) != null)
				{
					if (!m_Contains(cKnownFileAttributes.FileHash))
					{
						CElement cElement = new CElement();
						cElement.File = new CFile(cKnownFileAttributes.FileHash, cKnownFileAttributes.Date, folder, fileName, cKnownFileAttributes.Size, cKnownFileAttributes.Priority, cKnownFileAttributes.Permisions, cKnownFileAttributes.HashSet, cKnownFileAttributes.Comment, cKnownFileAttributes.Rating);
						cElement.SourcesList = null;
						cElement.Statistics = new CFileStatistics();
						m_FileList.Add(cElement);
						CKernel.NewSharedFile(cElement);
					}
				}
				else
				{
					m_EdonkeyHash.AddFile(text);
				}
			}
			return true;
		}

		private bool m_Contains(byte[] fileHash)
		{
			foreach (CElement file in m_FileList)
			{
				if (CKernel.SameHash(ref fileHash, ref file.File.FileHash))
				{
					return true;
				}
			}
			return false;
		}

		public void AddFile(string name, uint size, byte[] Hash, stDatosFuente[] sources)
		{
			CElement cElement;
			if (m_Contains(Hash))
			{
				CLog.Log(Constants.Log.Notify, "FIL_DUP", name);
				cElement = this[Hash];
			}
			else
			{
				CFile file = new CFile(Hash, name, size);
				cElement = new CElement();
				cElement.File = file;
				cElement.Statistics = new CFileStatistics();
				m_FileList.Add(cElement);
				CKernel.NewFile(cElement);
				CLog.Log(Constants.Log.Notify, "FIL_ADDED", name);
			}
			if (cElement.SourcesList == null && (cElement.File.FileStatus == Protocol.FileState.Ready || cElement.File.FileStatus == Protocol.FileState.Completing))
			{
				CSourcesList sourcesList = new CSourcesList(cElement);
				cElement.SourcesList = sourcesList;
				if (CKernel.ServersList.ActiveServer != null)
				{
					CKernel.ServersList.ActiveServer.RequestSources(cElement.File.FileHash, cElement.File.FileSize);
				}
			}
			if (cElement.SourcesList != null && (cElement.File.FileStatus == Protocol.FileState.Ready || cElement.File.FileStatus == Protocol.FileState.Completing) && sources != null)
			{
				CKernel.ClientsList.AddClientsToFile(sources, Hash);
			}
		}

		public void AddFile(string fichero, byte[] Hash, ArrayList HashSet)
		{
			FileInfo fileInfo = new FileInfo(fichero);
			CFile file = new CFile(Hash, File.GetLastWriteTime(fichero).ToUniversalTime(), Path.GetDirectoryName(fichero), Path.GetFileName(fichero), (uint)fileInfo.Length, Constants.Priority.Normal, 0, HashSet, "", 0);
			AddFile(file);
			SaveList("");
		}

		private void AddFile(CFile file)
		{
			if (!m_Contains(file.FileHash))
			{
				CElement cElement = new CElement();
				cElement.File = file;
				cElement.Statistics = new CFileStatistics();
				m_FileList.Add(cElement);
				if ((file.FileStatus == Protocol.FileState.Ready || cElement.File.FileStatus == Protocol.FileState.Completing) && !file.Completed)
				{
					cElement.SourcesList = new CSourcesList(cElement);
					cElement.Comments = new CedonkeyComments(cElement);
				}
				if (!file.Completed)
				{
					CKernel.NewFile(cElement);
				}
				else
				{
					CKernel.NewSharedFile(cElement);
				}
			}
			else
			{
				CLog.Log(Constants.Log.Notify, "FIL_DUP", CKernel.HashToString(file.FileHash));
				file = null;
			}
		}

		public void LoadEnded()
		{
			SaveList("");
			if (CKernel.ServersList.ActiveServer != null && m_IncompleteLoaded)
			{
				CKernel.ServersList.ActiveServer.PublishSharedFiles();
			}
		}

		private void m_LoadFilesFromFolderRecursive(string folder)
		{
			m_LoadFilesFromFolder(folder);
			string[] directories = Directory.GetDirectories(folder);
			for (int i = 0; i < directories.Length; i++)
			{
				m_LoadFilesFromFolderRecursive(directories[i]);
			}
		}

		public void LoadSharedFiles()
		{
			m_IncompleteLoaded = false;
			m_LoadKnownFiles("", showErrorMessage: true);
			LoadIncompletedFiles();
			if (CKernel.Preferences.GetStringArray("SharedFolders") != null)
			{
				string[] stringArray = CKernel.Preferences.GetStringArray("SharedFolders");
				foreach (string text in stringArray)
				{
					if (text[0] == '+')
					{
						string folder = text.Substring(1);
						m_LoadFilesFromFolderRecursive(folder);
					}
					else
					{
						m_LoadFilesFromFolder(text);
					}
				}
			}
			foreach (CCategory item in CKernel.CategoriesList.List)
			{
				if (item.Folder != null && item.Folder.Length > 0)
				{
					m_LoadFilesFromFolder(item.Folder);
				}
			}
			if (m_KnownMetList != null)
			{
				m_KnownMetList.Clear();
			}
			if (m_EdonkeyHash != null && m_EdonkeyHash.Files.Count > 0)
			{
				m_EdonkeyHash.DoHashes();
			}
			else
			{
				LoadEnded();
			}
			m_KnownMetList = null;
			m_IncompleteLoaded = true;
		}

		public void RefreshSharedList()
		{
			if (m_EdonkeyHash != null && m_EdonkeyHash.Hashing)
			{
				return;
			}
			m_ClearDeletedFiles();
			m_LoadKnownFiles("", showErrorMessage: true);
			string[] stringArray = CKernel.Preferences.GetStringArray("SharedFolders");
			foreach (string text in stringArray)
			{
				if (text[0] == '+')
				{
					string folder = text.Substring(1);
					m_LoadFilesFromFolderRecursive(folder);
				}
				else
				{
					m_LoadFilesFromFolder(text);
				}
			}
			if (m_KnownMetList != null)
			{
				m_KnownMetList.Clear();
			}
			if (m_EdonkeyHash != null && m_EdonkeyHash.Files.Count > 0)
			{
				m_EdonkeyHash.DoHashes();
			}
			else
			{
				LoadEnded();
			}
			m_KnownMetList = null;
			if (CKernel.ServersList.ActiveServer != null)
			{
				CKernel.ServersList.ActiveServer.AllFilesPublished = false;
			}
		}

		public void EmptyFileToSharedFile(CFile file)
		{
			CElement cElement = this[file.FileHash];
			if (cElement != null)
			{
				CKernel.NewSharedFile(cElement);
			}
			if (CKernel.ServersList.ActiveServer != null)
			{
				CKernel.ServersList.ActiveServer.PublishSharedFile(cElement);
			}
		}

		public void DeleteFile(string strFileHash)
		{
			CElement cElement = this[CKernel.StringToHash(strFileHash)];
			if (cElement != null && cElement.File.FileStatus == Protocol.FileState.Complete)
			{
				if (cElement.SourcesList != null)
				{
					m_StopFile(cElement);
				}
				if (cElement.Comments != null)
				{
					cElement.Comments.Element = null;
				}
				cElement.Comments = null;
				try
				{
					File.Delete(cElement.File.CompleteName);
				}
				catch
				{
				}
				cElement.File = null;
				m_FileList.Remove(cElement);
				cElement = null;
			}
		}

		public void LoadIncompletedFiles()
		{
			string[] stringArray = CKernel.Preferences.GetStringArray("TempFolders");
			foreach (string path in stringArray)
			{
				try
				{
					string[] files = Directory.GetFiles(path);
					string[] array = files;
					foreach (string path2 in array)
					{
						if (Path.GetExtension(path2).Equals(".part"))
						{
							CFile cFile = new CFile(Path.GetDirectoryName(path2), Path.GetFileName(path2));
							if (cFile.FileHash != null)
							{
								AddFile(cFile);
							}
						}
					}
				}
				catch (Exception)
				{
				}
			}
		}

		public void AddNewIncompleteFolder(string folder)
		{
			try
			{
				string[] files = Directory.GetFiles(folder);
				string[] array = files;
				foreach (string path in array)
				{
					if (Path.GetExtension(path).Equals(".part"))
					{
						CFile cFile = new CFile(Path.GetDirectoryName(path), Path.GetFileName(path));
						if (cFile.FileHash != null)
						{
							AddFile(cFile);
						}
					}
				}
			}
			catch (IOException)
			{
			}
		}

		public void RemoveIncompleteFolder(string folder)
		{
			ArrayList arrayList = new ArrayList();
			lock (m_FileList.SyncRoot)
			{
				foreach (CElement file in m_FileList)
				{
					if (!file.File.Completed && Path.GetDirectoryName(file.File.CompleteName) == folder)
					{
						arrayList.Add(file);
					}
				}
			}
			foreach (CElement item in arrayList)
			{
				m_StopFile(item);
				item.File.CloseFile();
				item.File = null;
				m_FileList.Remove(item);
			}
		}

		public void AddSource(byte[] FileHash, ref CClient client)
		{
			CElement cElement = this[FileHash];
			if (cElement != null && cElement != null && !cElement.File.Completed)
			{
				cElement.SourcesList.AddSource(client, ignoreMax: false);
			}
		}

		public void CancelFilesHashing()
		{
			if (m_EdonkeyHash != null)
			{
				m_EdonkeyHash.KillThread();
			}
		}

		private void m_StopFile(CElement Element)
		{
			if (Element != null && Element.SourcesList != null)
			{
				Element.SourcesList.Clean();
				Element.SourcesList = null;
			}
		}

		public void StopFile(byte[] FileHash)
		{
			CElement cElement = this[FileHash];
			if (cElement != null && cElement.File.FileStatus == Protocol.FileState.Ready)
			{
				m_StopFile(cElement);
				cElement.File.FileStatus = Protocol.FileState.Stopped;
			}
		}

		public void CompleteFile(string strFileHash)
		{
			CElement cElement = this[CKernel.StringToHash(strFileHash)];
			if (cElement != null)
			{
				m_StopFile(cElement);
				cElement.File.FileStatus = Protocol.FileState.Complete;
				CLog.Log(Constants.Log.Notify, "FIL_COMPLETED", cElement.File.FileName);
				cElement.Statistics.TimeCompleted = DateTime.Now;
				if (CKernel.Preferences.GetBool("StartNextStoppedFile"))
				{
					m_StartNextPausedFile(cElement.File.CategoryID);
				}
			}
		}

		private void m_StartNextPausedFile(uint category)
		{
			CElement cElement = null;
			lock (m_FileList.SyncRoot)
			{
				foreach (CElement file in m_FileList)
				{
					if (file.File.FileStatus != Protocol.FileState.Stopped && file.File.FileStatus != Protocol.FileState.Pause)
					{
						continue;
					}
					if (cElement == null)
					{
						cElement = file;
					}
					else if (file.File.CategoryID == category)
					{
						if (cElement.File.CategoryID != category)
						{
							cElement = file;
						}
						else if (cElement.File.DownPriority < file.File.DownPriority)
						{
							cElement = file;
						}
					}
					else if (cElement.File.CategoryID != category && cElement.File.DownPriority < file.File.DownPriority)
					{
						cElement = file;
					}
				}
			}
			if (cElement != null)
			{
				ResumeFile(CKernel.HashToString(cElement.File.FileHash));
			}
		}

		public void CloseDownloads(string strFileHash, bool stop)
		{
			if (strFileHash.Length == 0)
			{
				foreach (CElement value in Values)
				{
					if (value.SourcesList != null)
					{
						value.SourcesList.Clean();
					}
					value.SourcesList = null;
				}
				if (stop)
				{
					m_FileListThread.Abort();
				}
			}
			else
			{
				CElement element = this[CKernel.StringToHash(strFileHash)];
				m_StopFile(element);
			}
		}

		public void ResumeFile(string strFileHash)
		{
			CElement cElement = this[CKernel.StringToHash(strFileHash)];
			if (cElement == null || cElement.SourcesList != null || (cElement.File.FileStatus != Protocol.FileState.Stopped && cElement.File.FileStatus != Protocol.FileState.Pause))
			{
				return;
			}
			cElement.SourcesList = new CSourcesList(cElement);
			cElement.File.FileStatus = Protocol.FileState.Ready;
			if (cElement.Comments == null)
			{
				cElement.Comments = new CedonkeyComments(cElement);
			}
			cElement.Statistics.ResetStartTime();
			lock (CKernel.Queue.List.SyncRoot)
			{
				foreach (CClient item in CKernel.Queue.List)
				{
					if (item.UploadElement == cElement)
					{
						CKernel.ClientsList.AddClientToFile(item, cElement.File.FileHash);
					}
				}
				if (CKernel.ServersList.ActiveServer != null)
				{
					CKernel.ServersList.ActiveServer.RequestSources(cElement.File.FileHash, cElement.File.FileSize);
				}
			}
		}

		public void CancelFile(string strFileHash)
		{
			CElement cElement = this[CKernel.StringToHash(strFileHash)];
			if (cElement != null && cElement.File.FileStatus != Protocol.FileState.Complete)
			{
				cElement.File.FileStatus = Protocol.FileState.Stopped;
				if (cElement.SourcesList != null)
				{
					m_StopFile(cElement);
				}
				if (cElement.Comments != null)
				{
					cElement.Comments.Element = null;
				}
				cElement.Comments = null;
				cElement.File.CancelFile();
				cElement.File = null;
				m_FileList.Remove(cElement);
				cElement = null;
			}
		}

		public void SetDownloadPriority(string strFileHash, Constants.Priority priority)
		{
			CElement cElement = this[CKernel.StringToHash(strFileHash)];
			if (cElement != null && cElement.File.DownPriority != priority && cElement.File.FileStatus != Protocol.FileState.Complete)
			{
				cElement.File.DownPriority = priority;
				CKernel.ClientsList.SwapClientsToHigherPriorityFile();
			}
		}

		public void SetFileCategory(string strFileHash, string category)
		{
			CElement cElement = this[CKernel.StringToHash(strFileHash)];
			if (cElement != null)
			{
				CCategory categoryByName = CKernel.CategoriesList.GetCategoryByName(category);
				if (categoryByName != null)
				{
					cElement.File.CategoryID = categoryByName.ID;
				}
				else
				{
					cElement.File.CategoryID = 0u;
				}
			}
		}

		public void UnMarkFilesWithCategory(uint catID)
		{
			lock (m_FileList.SyncRoot)
			{
				foreach (CElement file in m_FileList)
				{
					if (file.File.CategoryID == catID)
					{
						file.File.CategoryID = 0u;
					}
				}
			}
		}

		public void CheckAllFilesForAllCategories()
		{
			lock (m_FileList.SyncRoot)
			{
				foreach (CElement file in m_FileList)
				{
					if (!file.File.Completed && file.File.CategoryID == 0)
					{
						file.File.CategoryID = CKernel.CategoriesList.GetAutoCategory(file.File.FileName);
					}
				}
			}
		}

		private void m_ProcessFiles()
		{
			float num = 0f;
			int millisecondsTimeout = 1000;
			uint num2 = 0u;
			Thread.Sleep(1000);
			while (m_FileListThread.IsAlive)
			{
				try
				{
					DateTime now = DateTime.Now;
					CKernel.ConnectionsList.CheckTimeOuts();
					if (m_OSigInterval >= 30)
					{
						CKernel.OSig("");
						m_OSigInterval = 0;
					}
					else
					{
						m_OSigInterval++;
					}
					CKernel.SourcesOld.CleanOldSources();
					num = 0f;
					num2 = 0u;
					lock (m_FileList.SyncRoot)
					{
						foreach (CElement file in m_FileList)
						{
							if (file.SourcesList != null)
							{
								file.SourcesList.Process();
							}
							if (file.SourcesList != null)
							{
								num += file.SourcesList.GetDownloadSpeed();
							}
							if (file.SourcesList != null)
							{
								num2 += (uint)file.SourcesList.Count();
							}
						}
					}
					m_GlobalDownSpeed = num;
					m_TotalSources = num2;
					m_relayAdjust--;
					if (m_relayAdjust == 0)
					{
						m_relayAdjust = 5;
						AdjustSpeed();
					}
					TimeSpan timeSpan = DateTime.Now - now;
					millisecondsTimeout = ((timeSpan.TotalMilliseconds > 1000.0) ? 1 : (1000 - (int)timeSpan.TotalMilliseconds));
				}
				catch (Exception ex)
				{
					CLog.Log(Constants.Log.Info, ex.ToString());
				}
				Thread.Sleep(millisecondsTimeout);
			}
		}

		private void AdjustSpeed()
		{
			float num = 0f;
			num = CKernel.Preferences.GetFloat("MaxDownloadRate") / (m_GlobalDownSpeed + 0.001f);
			lock (m_FileList.SyncRoot)
			{
				float num2 = CKernel.Preferences.GetFloat("MaxDownloadRate") * 1024f * 0.2f;
				foreach (CElement file in m_FileList)
				{
					if (file.SourcesList == null || !(file.SourcesList.GetDownloadSpeed() > 0f))
					{
						continue;
					}
					lock (file.SourcesList.SyncRoot())
					{
						foreach (CClient sources in file.SourcesList)
						{
							if (sources.DownloadState == Protocol.DownloadState.Downloading && sources.connection != null)
							{
								int num3 = (int)((float)sources.connection.DownloadLimit * num);
								if (num3 < 10)
								{
									num3 = 10;
								}
								if ((float)num3 > num2)
								{
									num3 = (int)num2;
								}
								if (sources.connection != null)
								{
									sources.connection.DownloadLimit = num3;
								}
							}
						}
					}
				}
			}
		}
	}
	public class CFileStatistics
	{
		private ushort[] m_UploadAvaibility;

		private uint m_SessionRequests;

		private ulong m_SessionUpload;

		private ulong m_SessionDownload;

		private ulong m_SessionDownloadWebCache;

		private DateTime m_StartTime;

		private DateTime m_TimeCompleted;

		private int m_QueuedClients;

		public ushort[] UploadAvaibility => m_UploadAvaibility;

		public uint SessionRequests => m_SessionRequests;

		public ulong SessionUpload => m_SessionUpload;

		public ulong SessionDownload => m_SessionDownload;

		public ulong SessionDownloadWebCache => m_SessionDownloadWebCache;

		public DateTime StartTime => m_StartTime;

		public DateTime TimeCompleted
		{
			get
			{
				return m_TimeCompleted;
			}
			set
			{
				m_TimeCompleted = value;
			}
		}

		public int QueuedClients => m_QueuedClients;

		public CFileStatistics()
		{
			m_StartTime = DateTime.Now;
			m_TimeCompleted = DateTime.MinValue;
		}

		public float GetAvgDown()
		{
			TimeSpan timeSpan = ((!(m_TimeCompleted == DateTime.MinValue)) ? (m_TimeCompleted - m_StartTime) : (DateTime.Now - m_StartTime));
			return (float)Math.Round((float)m_SessionDownload / 1024f / ((float)timeSpan.TotalSeconds + 1f), 1);
		}

		public float GetAvgUp()
		{
			TimeSpan timeSpan = ((!(m_TimeCompleted == DateTime.MinValue)) ? (m_TimeCompleted - m_StartTime) : (DateTime.Now - m_StartTime));
			return (float)Math.Round((float)m_SessionUpload / 1024f / ((float)timeSpan.TotalSeconds + 1f), 1);
		}

		public void ResetStartTime()
		{
			if (m_SessionDownload == 0)
			{
				m_StartTime = DateTime.Now;
			}
		}

		public void AddUploadChunksAvaibility(byte[] chunkStatus)
		{
			m_QueuedClients++;
			if (chunkStatus == null)
			{
				return;
			}
			if (m_UploadAvaibility == null)
			{
				m_UploadAvaibility = new ushort[chunkStatus.Length];
			}
			else if (chunkStatus.Length != m_UploadAvaibility.Length)
			{
				return;
			}
			for (int i = 0; i != chunkStatus.Length; i++)
			{
				if (chunkStatus[i] == 3)
				{
					ushort[] uploadAvaibility;
					ushort[] array = (uploadAvaibility = m_UploadAvaibility);
					int num = i;
					nint num2 = num;
					array[num] = (ushort)(uploadAvaibility[num2] + 1);
				}
			}
		}

		public void RemoveUploadChunksAvaibility(byte[] chunkStatus)
		{
			if (m_QueuedClients > 0)
			{
				m_QueuedClients--;
			}
			if (chunkStatus == null)
			{
				return;
			}
			if (m_UploadAvaibility == null)
			{
				m_UploadAvaibility = new ushort[chunkStatus.Length];
			}
			else if (chunkStatus.Length != m_UploadAvaibility.Length)
			{
				return;
			}
			for (int i = 0; i != chunkStatus.Length; i++)
			{
				if (chunkStatus[i] == 3 && m_UploadAvaibility[i] > 0)
				{
					ushort[] uploadAvaibility;
					ushort[] array = (uploadAvaibility = m_UploadAvaibility);
					int num = i;
					nint num2 = num;
					array[num] = (ushort)(uploadAvaibility[num2] - 1);
				}
			}
		}

		public void IncSessionRequests()
		{
			m_SessionRequests++;
		}

		public void IncSessionUpload(uint uploaded)
		{
			m_SessionUpload += uploaded;
		}

		public void IncSessionDownload(uint downloaded)
		{
			m_SessionDownload += downloaded;
		}

		public void IncSessionDownloadWebCache(uint downloaded)
		{
			m_SessionDownload += downloaded;
			m_SessionDownloadWebCache += downloaded;
		}
	}
	[Serializable]
	public struct SFriend
	{
		public string Name;

		public uint ID;

		public ushort Port;

		public uint ServerIP;

		public ushort ServerPort;

		public string Software;

		public uint Version;

		public DateTime LastOnline;

		public byte[] UserHash;

		public string OurName;

		public bool FriendSlot;
	}
	internal class CFriendsList
	{
		public ArrayList List;

		private string _xmlRootNode;

		private string _version;

		private string _currentversion;

		private string _configDirectory;

		private string _fileName;

		public CFriendsList()
		{
			_xmlRootNode = "lphantFriendsList";
			_version = "0.2";
			_configDirectory = CKernel.DllDirectory;
			_fileName = "friends.xml";
			List = new ArrayList();
			Load();
		}

		private int m_FindFriend(uint ID, byte[] ClientHash, ushort Port)
		{
			if (ClientHash != null)
			{
				for (int i = 0; i != List.Count; i++)
				{
					SFriend sFriend = (SFriend)List[i];
					byte[] Hash = sFriend.UserHash;
					if (Hash != null && CKernel.SameHash(ref ClientHash, ref Hash))
					{
						return i;
					}
				}
			}
			for (int j = 0; j != List.Count; j++)
			{
				SFriend sFriend = (SFriend)List[j];
				if (sFriend.ID == ID)
				{
					sFriend = (SFriend)List[j];
					if (sFriend.Port == Port)
					{
						return j;
					}
				}
			}
			return -1;
		}

		public void ChangeFriendSlotAssigned(uint ID, byte[] ClientHash, ushort Port, bool assigned)
		{
			int num = m_FindFriend(ID, ClientHash, Port);
			if (num >= 0)
			{
				SFriend sFriend = (SFriend)List[num];
				sFriend.FriendSlot = assigned;
				CClient client = CKernel.ClientsList.GetClient(sFriend.ID, sFriend.Port, sFriend.ServerIP, sFriend.UserHash);
				List[num] = sFriend;
				if (client != null)
				{
					Constants.FriendLevel friendStatus = ((!assigned) ? Constants.FriendLevel.Friend : Constants.FriendLevel.FriendSlot);
					client.FriendStatus = friendStatus;
				}
				Save();
			}
		}

		public void Add(uint ID, ushort Port, uint ServerIP, byte[] ClientHash, ushort ServerPort, string OurName, string Name, string Software, uint Version)
		{
			int num = m_FindFriend(ID, ClientHash, Port);
			if (num >= 0)
			{
				SFriend sFriend = (SFriend)List[num];
				if (OurName != "")
				{
					sFriend.OurName = OurName;
				}
				sFriend.Name = Name;
				sFriend.ID = ID;
				sFriend.Port = Port;
				if (ServerIP != 0)
				{
					sFriend.ServerIP = ServerIP;
				}
				if (ServerPort != 0)
				{
					sFriend.ServerPort = ServerPort;
				}
				sFriend.LastOnline = DateTime.Now;
				if (Software != null)
				{
					sFriend.Software = Software;
				}
				if (Version != 0)
				{
					sFriend.Version = Version;
				}
				if (ClientHash != null)
				{
					sFriend.UserHash = ClientHash;
				}
				List[num] = sFriend;
			}
			else
			{
				SFriend sFriend2 = new SFriend
				{
					OurName = OurName,
					Name = Name,
					UserHash = ClientHash,
					ID = ID,
					Port = Port,
					ServerPort = ServerPort,
					ServerIP = ServerIP,
					LastOnline = DateTime.Now,
					Software = Software,
					Version = Version,
					FriendSlot = false
				};
				List.Add(sFriend2);
				Constants.FriendLevel friendLevel = Constants.FriendLevel.Friend;
				CKernel.ClientsList.AddClient(sFriend2.ID, sFriend2.Port, 0u, sFriend2.UserHash, sFriend2.Port, null, friendLevel);
			}
			Save();
		}

		public void Delete(byte[] ClientHash, uint ID, ushort Port)
		{
			int num = m_FindFriend(ID, ClientHash, Port);
			if (num >= 0)
			{
				CClient client = CKernel.ClientsList.GetClient(ID, Port, 0u, ClientHash);
				if (client != null)
				{
					client.FriendStatus = Constants.FriendLevel.NoFriend;
				}
				List.RemoveAt(num);
				Save();
			}
		}

		public bool Save()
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
				catch
				{
					return false;
				}
				return true;
			}
		}

		public bool Load()
		{
			//IL_0000: Unknown result type (might be due to invalid IL or missing references)
			//IL_0006: Expected O, but got Unknown
			try
			{
				XmlDocument val = new XmlDocument();
				val.Load(Path.Combine(_configDirectory, _fileName));
				_currentversion = ((XmlNode)((XmlNode)val.DocumentElement).Attributes["version"]).InnerText;
				return SetValueFromXmlElement(((XmlNode)val.DocumentElement)["Friends"]);
			}
			catch (FileNotFoundException)
			{
				return false;
			}
			catch (Exception ex2)
			{
				Console.WriteLine("Exception while load FriendsList from stream :\n" + ex2.Message);
				return false;
			}
		}

		private bool SetValueFromXmlElement(XmlElement element)
		{
			//IL_001b: Unknown result type (might be due to invalid IL or missing references)
			//IL_0021: Expected O, but got Unknown
			try
			{
				XmlNodeList childNodes = ((XmlNode)element).ChildNodes;
				foreach (XmlElement item in childNodes)
				{
					XmlElement val = item;
					if (!(((XmlNode)val).Name == "Friend"))
					{
						continue;
					}
					SFriend sFriend = new SFriend
					{
						FriendSlot = false
					};
					if (((XmlNode)((XmlNode)val).Attributes["UserHash"]).InnerText != "")
					{
						byte[] userHash = null;
						switch (_currentversion)
						{
						case "0.1":
							userHash = new byte[((XmlNode)((XmlNode)val).Attributes["UserHash"]).InnerText.Length];
							userHash = Encoding.Default.GetBytes(((XmlNode)((XmlNode)val).Attributes["UserHash"]).InnerText);
							break;
						case "0.2":
							userHash = Convert.FromBase64String(((XmlNode)((XmlNode)val).Attributes["UserHash"]).InnerText);
							break;
						}
						sFriend.UserHash = userHash;
					}
					else
					{
						sFriend.UserHash = null;
					}
					sFriend.ID = uint.Parse(((XmlNode)((XmlNode)val).Attributes["ID"]).InnerText);
					sFriend.OurName = ((XmlNode)((XmlNode)val).Attributes["OurName"]).InnerText;
					sFriend.Name = ((XmlNode)((XmlNode)val).Attributes["Name"]).InnerText;
					sFriend.Port = ushort.Parse(((XmlNode)((XmlNode)val).Attributes["Port"]).InnerText);
					sFriend.Software = ((XmlNode)((XmlNode)val).Attributes["Software"]).InnerText;
					sFriend.Version = uint.Parse(((XmlNode)((XmlNode)val).Attributes["Version"]).InnerText);
					ref DateTime lastOnline = ref sFriend.LastOnline;
					lastOnline = new DateTime(long.Parse(((XmlNode)((XmlNode)val).Attributes["LastOnline"]).InnerText));
					if (((XmlNode)val).Attributes["FriendSlot"] != null)
					{
						sFriend.FriendSlot = bool.Parse(((XmlNode)((XmlNode)val).Attributes["FriendSlot"]).InnerText);
					}
					List.Add(sFriend);
					Constants.FriendLevel friendLevel = ((!sFriend.FriendSlot) ? Constants.FriendLevel.Friend : Constants.FriendLevel.FriendSlot);
					CKernel.ClientsList.AddClient(sFriend.ID, sFriend.Port, 0u, sFriend.UserHash, sFriend.Port, null, friendLevel);
				}
			}
			catch
			{
				CLog.Log(Constants.Log.Info, "Error loading friends list");
				return false;
			}
			return true;
		}

		private XmlElement ToXmlElement(XmlDocument doc)
		{
			XmlElement val = doc.CreateElement("Friends");
			for (int i = 0; i < List.Count; i++)
			{
				SFriend sFriend = (SFriend)List[i];
				XmlElement val2 = doc.CreateElement("Friend");
				XmlAttribute val3 = doc.CreateAttribute("UserHash");
				if (sFriend.UserHash != null)
				{
					switch (_version)
					{
					case "0.1":
						((XmlNode)val3).InnerText = Encoding.Default.GetString(sFriend.UserHash);
						break;
					case "0.2":
						((XmlNode)val3).InnerText = Convert.ToBase64String(sFriend.UserHash);
						break;
					}
				}
				else
				{
					((XmlNode)val3).InnerText = "";
				}
				((XmlNode)val2).Attributes.Append(val3);
				val3 = doc.CreateAttribute("ID");
				((XmlNode)val3).InnerText = sFriend.ID.ToString();
				((XmlNode)val2).Attributes.Append(val3);
				val3 = doc.CreateAttribute("OurName");
				((XmlNode)val3).InnerText = sFriend.OurName;
				((XmlNode)val2).Attributes.Append(val3);
				val3 = doc.CreateAttribute("Name");
				((XmlNode)val3).InnerText = sFriend.Name;
				((XmlNode)val2).Attributes.Append(val3);
				val3 = doc.CreateAttribute("Port");
				((XmlNode)val3).InnerText = sFriend.Port.ToString();
				((XmlNode)val2).Attributes.Append(val3);
				val3 = doc.CreateAttribute("Software");
				((XmlNode)val3).InnerText = sFriend.Software;
				((XmlNode)val2).Attributes.Append(val3);
				val3 = doc.CreateAttribute("Version");
				((XmlNode)val3).InnerText = sFriend.Version.ToString();
				((XmlNode)val2).Attributes.Append(val3);
				val3 = doc.CreateAttribute("LastOnline");
				((XmlNode)val3).InnerText = sFriend.LastOnline.Ticks.ToString();
				((XmlNode)val2).Attributes.Append(val3);
				val3 = doc.CreateAttribute("FriendSlot");
				((XmlNode)val3).InnerText = sFriend.FriendSlot.ToString();
				((XmlNode)val2).Attributes.Append(val3);
				((XmlNode)val).AppendChild((XmlNode)(object)val2);
			}
			return val;
		}
	}
	internal class CGapList : SortedList
	{
		private uint filesize;

		public CGapList(uint filesize)
		{
			this.filesize = filesize - 1;
			base.Add(0, this.filesize);
		}

		public void Add(uint start, uint end)
		{
			if (end > filesize)
			{
				end = filesize;
			}
			for (int num = Count - 1; num >= 0; num--)
			{
				uint num2 = (uint)GetKey(num);
				uint num3 = (uint)GetByIndex(num);
				if (num2 >= start && num3 <= end)
				{
					RemoveAt(num);
				}
				else if (num2 >= start && num2 <= end)
				{
					end = num3;
					RemoveAt(num);
				}
				else if (num3 <= end && num3 >= start)
				{
					start = num2;
					RemoveAt(num);
				}
				else if (start >= num2 && end <= num3)
				{
					return;
				}
			}
			int num4 = IndexOfValue(start - 1);
			if (num4 != -1)
			{
				start = (uint)GetKey(num4);
				RemoveAt(num4);
			}
			int num5 = IndexOfKey(end + 1);
			if (num5 != -1)
			{
				end = (uint)GetByIndex(num5);
				RemoveAt(num5);
			}
			base.Add(start, end);
		}

		public void Fill(uint start, uint end)
		{
			if (end > filesize)
			{
				end = filesize;
			}
			for (int num = Count - 1; num >= 0; num--)
			{
				uint num2 = (uint)GetKey(num);
				uint num3 = (uint)GetByIndex(num);
				if (num2 >= start && num3 <= end)
				{
					RemoveAt(num);
				}
				else if (num2 >= start && num2 <= end)
				{
					RemoveAt(num);
					base.Add(end + 1, num3);
				}
				else if (num3 <= end && num3 >= start)
				{
					RemoveAt(num);
					base.Add(num2, start - 1);
				}
				else if (start >= num2 && end <= num3)
				{
					RemoveAt(num);
					base.Add(num2, start - 1);
					base.Add(end + 1, num3);
					break;
				}
			}
		}

		public uint RemainingBytes()
		{
			uint num = 0u;
			for (int i = 0; i != Count; i++)
			{
				num += (uint)GetByIndex(i) - (uint)GetKey(i) + 1;
			}
			return num;
		}
	}
	internal class CHash
	{
		public class MD4
		{
			private const int BLOCK_LENGTH = 64;

			private uint[] context = new uint[4];

			private long count;

			private byte[] buffer = new byte[64];

			private uint[] X = new uint[16];

			public MD4()
			{
				engineReset();
			}

			private MD4(MD4 md)
				: this()
			{
				context = (uint[])md.context.Clone();
				buffer = (byte[])md.buffer.Clone();
				count = md.count;
			}

			public object Clone()
			{
				return new MD4(this);
			}

			private void engineReset()
			{
				context[0] = 1732584193u;
				context[1] = 4023233417u;
				context[2] = 2562383102u;
				context[3] = 271733878u;
				count = 0L;
				for (int i = 0; i < 64; i++)
				{
					buffer[i] = 0;
				}
			}

			private void engineUpdate(byte b)
			{
				int num = (int)(count % 64);
				count++;
				buffer[num] = b;
				if (num == 63)
				{
					transform(ref buffer, 0);
				}
			}

			private void engineUpdate(byte[] input, int offset, int len)
			{
				if (offset < 0 || len < 0 || (long)offset + (long)len > input.Length)
				{
					throw new ArgumentOutOfRangeException();
				}
				int num = (int)(count % 64);
				count += len;
				int num2 = 64 - num;
				int i = 0;
				if (len >= num2)
				{
					Array.Copy(input, offset + i, buffer, num, num2);
					transform(ref buffer, 0);
					for (i = num2; i + 64 - 1 < len; i += 64)
					{
						transform(ref input, offset + i);
					}
					num = 0;
				}
				if (i < len)
				{
					Array.Copy(input, offset + i, buffer, num, len - i);
				}
			}

			private byte[] engineDigest()
			{
				int num = (int)(count % 64);
				int num2 = ((num < 56) ? (56 - num) : (120 - num));
				byte[] array = new byte[num2 + 8];
				array[0] = 128;
				for (int i = 0; i < 8; i++)
				{
					array[num2 + i] = (byte)(count * 8 >> 8 * i);
				}
				engineUpdate(array, 0, array.Length);
				byte[] array2 = new byte[16];
				for (int j = 0; j < 4; j++)
				{
					for (int k = 0; k < 4; k++)
					{
						array2[j * 4 + k] = (byte)(context[j] >> 8 * k);
					}
				}
				engineReset();
				return array2;
			}

			public byte[] GetByteHashFromString(string s)
			{
				byte[] bytes = Encoding.UTF8.GetBytes(s);
				MD4 mD = new MD4();
				mD.engineUpdate(bytes, 0, bytes.Length);
				return mD.engineDigest();
			}

			public byte[] GetByteHashFromBytes(byte[] b)
			{
				MD4 mD = new MD4();
				mD.engineUpdate(b, 0, b.Length);
				return mD.engineDigest();
			}

			public string GetHexHashFromBytes(byte[] b)
			{
				byte[] byteHashFromBytes = GetByteHashFromBytes(b);
				return bytesToHex(byteHashFromBytes, byteHashFromBytes.Length);
			}

			public byte[] GetByteHashFromByte(byte b)
			{
				MD4 mD = new MD4();
				mD.engineUpdate(b);
				return mD.engineDigest();
			}

			public string GetHexHashFromByte(byte b)
			{
				byte[] byteHashFromByte = GetByteHashFromByte(b);
				return bytesToHex(byteHashFromByte, byteHashFromByte.Length);
			}

			public string GetHexHashFromString(string s)
			{
				byte[] byteHashFromString = GetByteHashFromString(s);
				return bytesToHex(byteHashFromString, byteHashFromString.Length);
			}

			private static string bytesToHex(byte[] a, int len)
			{
				string text = BitConverter.ToString(a);
				StringBuilder stringBuilder = new StringBuilder((len - 2) / 2);
				for (int i = 0; i < text.Length; i++)
				{
					if (text[i] != '-')
					{
						stringBuilder.Append(text[i]);
					}
				}
				return stringBuilder.ToString();
			}

			private void transform(ref byte[] block, int offset)
			{
				for (int i = 0; i < 16; i++)
				{
					X[i] = (uint)((block[offset++] & 0xFF) | ((block[offset++] & 0xFF) << 8) | ((block[offset++] & 0xFF) << 16) | ((block[offset++] & 0xFF) << 24));
				}
				uint a = context[0];
				uint num = context[1];
				uint num2 = context[2];
				uint num3 = context[3];
				a = FF(a, num, num2, num3, X[0], 3);
				num3 = FF(num3, a, num, num2, X[1], 7);
				num2 = FF(num2, num3, a, num, X[2], 11);
				num = FF(num, num2, num3, a, X[3], 19);
				a = FF(a, num, num2, num3, X[4], 3);
				num3 = FF(num3, a, num, num2, X[5], 7);
				num2 = FF(num2, num3, a, num, X[6], 11);
				num = FF(num, num2, num3, a, X[7], 19);
				a = FF(a, num, num2, num3, X[8], 3);
				num3 = FF(num3, a, num, num2, X[9], 7);
				num2 = FF(num2, num3, a, num, X[10], 11);
				num = FF(num, num2, num3, a, X[11], 19);
				a = FF(a, num, num2, num3, X[12], 3);
				num3 = FF(num3, a, num, num2, X[13], 7);
				num2 = FF(num2, num3, a, num, X[14], 11);
				num = FF(num, num2, num3, a, X[15], 19);
				a = GG(a, num, num2, num3, X[0], 3);
				num3 = GG(num3, a, num, num2, X[4], 5);
				num2 = GG(num2, num3, a, num, X[8], 9);
				num = GG(num, num2, num3, a, X[12], 13);
				a = GG(a, num, num2, num3, X[1], 3);
				num3 = GG(num3, a, num, num2, X[5], 5);
				num2 = GG(num2, num3, a, num, X[9], 9);
				num = GG(num, num2, num3, a, X[13], 13);
				a = GG(a, num, num2, num3, X[2], 3);
				num3 = GG(num3, a, num, num2, X[6], 5);
				num2 = GG(num2, num3, a, num, X[10], 9);
				num = GG(num, num2, num3, a, X[14], 13);
				a = GG(a, num, num2, num3, X[3], 3);
				num3 = GG(num3, a, num, num2, X[7], 5);
				num2 = GG(num2, num3, a, num, X[11], 9);
				num = GG(num, num2, num3, a, X[15], 13);
				a = HH(a, num, num2, num3, X[0], 3);
				num3 = HH(num3, a, num, num2, X[8], 9);
				num2 = HH(num2, num3, a, num, X[4], 11);
				num = HH(num, num2, num3, a, X[12], 15);
				a = HH(a, num, num2, num3, X[2], 3);
				num3 = HH(num3, a, num, num2, X[10], 9);
				num2 = HH(num2, num3, a, num, X[6], 11);
				num = HH(num, num2, num3, a, X[14], 15);
				a = HH(a, num, num2, num3, X[1], 3);
				num3 = HH(num3, a, num, num2, X[9], 9);
				num2 = HH(num2, num3, a, num, X[5], 11);
				num = HH(num, num2, num3, a, X[13], 15);
				a = HH(a, num, num2, num3, X[3], 3);
				num3 = HH(num3, a, num, num2, X[11], 9);
				num2 = HH(num2, num3, a, num, X[7], 11);
				num = HH(num, num2, num3, a, X[15], 15);
				uint[] array;
				(array = context)[0] = array[0] + a;
				(array = context)[1] = array[1] + num;
				(array = context)[2] = array[2] + num2;
				(array = context)[3] = array[3] + num3;
			}

			private uint FF(uint a, uint b, uint c, uint d, uint x, int s)
			{
				uint num = a + ((b & c) | (~b & d)) + x;
				return (num << s) | (num >> 32 - s);
			}

			private uint GG(uint a, uint b, uint c, uint d, uint x, int s)
			{
				uint num = a + ((b & (c | d)) | (c & d)) + x + 1518500249;
				return (num << s) | (num >> 32 - s);
			}

			private uint HH(uint a, uint b, uint c, uint d, uint x, int s)
			{
				uint num = a + (b ^ c ^ d) + x + 1859775393;
				return (num << s) | (num >> 32 - s);
			}
		}

		public ArrayList Files;

		private ArrayList m_HashSet;

		private Thread m_HashThread;

		private bool m_Hashing;

		public bool Hashing => m_Hashing;

		public ArrayList HashSet => m_HashSet;

		public CHash()
		{
			m_Hashing = false;
			m_HashSet = new ArrayList();
			Files = new ArrayList();
		}

		~CHash()
		{
			try
			{
				if (m_HashThread != null && m_HashThread.IsAlive)
				{
					m_HashThread.Abort();
				}
			}
			catch
			{
			}
		}

		public static byte[] HashChunk(byte[] chunk)
		{
			MD4 mD = new MD4();
			return mD.GetByteHashFromBytes(chunk);
		}

		public static ArrayList HashCrumbsInChunk(byte[] chunk)
		{
			_ = (uint)chunk.Length / 486400u;
			byte[] array = new byte[486400];
			uint num = 0u;
			uint num2 = 0u;
			MD4 mD = new MD4();
			ArrayList arrayList = new ArrayList();
			while (num2 < chunk.Length - 1)
			{
				num2 = num + 486400 - 1;
				if (num2 >= chunk.Length)
				{
					num2 = (uint)(chunk.Length - 1);
					array = new byte[num2 - num + 1];
				}
				Buffer.BlockCopy(chunk, (int)num, array, 0, (int)(num2 - num + 1));
				byte[] byteHashFromBytes = mD.GetByteHashFromBytes(array);
				byte[] array2 = new byte[8];
				Buffer.BlockCopy(byteHashFromBytes, 0, array2, 0, 8);
				arrayList.Add(array2);
				num = num2 + 1;
			}
			return arrayList;
		}

		public static uint GetChunksCount(uint size)
		{
			uint num = ((size % 9728000 != 0) ? 1u : 0u);
			return num + size / 9728000;
		}

		public static uint GetBadChunksCount(uint size)
		{
			return size / 9728000 + 1;
		}

		public static uint GetCrumbsCount(uint size)
		{
			uint num = ((size % 486400 != 0) ? 1u : 0u);
			return num + size / 486400;
		}

		public static uint GetChunkNumberAt(uint position)
		{
			return position / 9728000;
		}

		public static byte[] DoHashSetHash(ArrayList in_HashSet)
		{
			if (in_HashSet.Count == 0)
			{
				return null;
			}
			byte[] array = new byte[16 * in_HashSet.Count];
			int num = 0;
			foreach (byte[] item in in_HashSet)
			{
				Buffer.BlockCopy(item, 0, array, 16 * num, 16);
				num++;
			}
			byte[] array2 = new byte[16];
			MD4 mD = new MD4();
			return mD.GetByteHashFromBytes(array);
		}

		public byte[] DoFileHash(string fullPathFileName)
		{
			try
			{
				FileStream fileStream = new FileStream(fullPathFileName, FileMode.Open, FileAccess.Read, FileShare.Read);
				CLog.Log(Constants.Log.Notify, "HASHING_FILE", fullPathFileName);
				byte[] result = DoFileHash(fileStream);
				fileStream.Close();
				fileStream = null;
				return result;
			}
			catch
			{
				return null;
			}
		}

		public byte[] DoFileHash(FileStream file)
		{
			byte[] array = new byte[9728000];
			uint num = 0u;
			uint num2 = GetChunksCount((uint)file.Length);
			m_HashSet = new ArrayList();
			file.Seek(0L, SeekOrigin.Begin);
			while (true)
			{
				switch (num2)
				{
				case 1u:
				{
					byte[] array2 = new byte[file.Length - num];
					file.Read(array2, 0, (int)(file.Length - num));
					m_HashSet.Add(HashChunk(array2));
					if ((long)array2.Length == 9728000)
					{
						m_HashSet.Add(new byte[16]
						{
							49, 214, 207, 224, 209, 106, 233, 49, 183, 60,
							89, 215, 224, 192, 137, 192
						});
					}
					break;
				}
				default:
				{
					int num3 = file.Read(array, 0, 9728000);
					num += (uint)num3;
					m_HashSet.Add(HashChunk(array));
					GC.Collect();
					break;
				}
				case 0u:
				{
					array = null;
					byte[] array2 = null;
					GC.Collect();
					if (m_HashSet.Count == 1)
					{
						byte[] result = (byte[])m_HashSet[0];
						m_HashSet.Clear();
						return result;
					}
					return DoHashSetHash(m_HashSet);
				}
				}
				num2--;
			}
		}

		public void DoHashes()
		{
			if (!m_Hashing)
			{
				m_HashThread = new Thread(m_ExecuteThread);
				m_HashThread.Name = "Hash Thread";
				m_HashThread.Start();
			}
		}

		public void AddFile(string newfile)
		{
			foreach (string file in Files)
			{
				if (file == newfile)
				{
					return;
				}
			}
			Files.Add(newfile);
		}

		private void m_ExecuteThread()
		{
			m_Hashing = true;
			foreach (string file in Files)
			{
				byte[] array = DoFileHash(file);
				CLog.Log(Constants.Log.Notify, "HASH_END", Path.GetFileName(file));
				if (array != null)
				{
					CKernel.FilesList.AddFile(file, array, m_HashSet);
				}
			}
			Files.Clear();
			m_Hashing = false;
			CKernel.FilesList.LoadEnded();
		}

		public void KillThread()
		{
			if (m_HashThread != null && m_HashThread.IsAlive)
			{
				m_HashThread.Abort();
			}
		}
	}
	public delegate void DownloadedEventHandler(object sender, EventArgs e);
	internal class ChttpDownload
	{
		private string m_remoteUri;

		private string m_remoteInfoUri;

		private string m_fileName;

		private string m_path;

		private string m_fullpath;

		private string m_information;

		private bool m_isDownloaded;

		private Hashtable m_myInfo;

		private string m_nodeName;

		private string m_info;

		private string[] m_infoToLog;

		private Thread m_GetInfoThread;

		private Thread m_GetInfoXMLThread;

		private Thread m_DownloadFileThread;

		public string information => m_information;

		public event DownloadedEventHandler Downloaded;

		~ChttpDownload()
		{
			try
			{
				if (m_GetInfoThread != null && m_GetInfoThread.IsAlive)
				{
					m_GetInfoThread.Abort();
				}
				if (m_GetInfoXMLThread != null && m_GetInfoXMLThread.IsAlive)
				{
					m_GetInfoXMLThread.Abort();
				}
				if (m_DownloadFileThread != null && m_DownloadFileThread.IsAlive)
				{
					m_DownloadFileThread.Abort();
				}
			}
			catch
			{
			}
		}

		public bool DownloadFile(string remoteUri, string path, string fileName, bool IsThreaded)
		{
			m_remoteUri = remoteUri;
			m_path = path;
			m_fileName = fileName;
			if (IsThreaded)
			{
				m_DownloadFileThread = new Thread(m_DownloadFile);
				m_DownloadFileThread.Name = "m_DownloadFile";
				m_DownloadFileThread.Start();
			}
			else
			{
				m_DownloadFile();
			}
			return m_isDownloaded;
		}

		private void m_DownloadFile()
		{
			if (m_path.Length == 0)
			{
				m_path = CKernel.DllDirectory;
			}
			m_fullpath = Path.Combine(m_path, m_fileName);
			try
			{
				if (File.Exists(m_fullpath))
				{
					File.Copy(m_fullpath, m_fullpath + ".backup", overwrite: true);
				}
			}
			catch
			{
			}
			HttpWebRequest httpWebRequest = (HttpWebRequest)WebRequest.Create(m_remoteUri);
			httpWebRequest.UserAgent = "www.lphant.com";
			HttpWebResponse httpWebResponse = null;
			try
			{
				CLog.Log(Constants.Log.Notify, "FIL_ADDED", m_fileName);
				httpWebResponse = (HttpWebResponse)httpWebRequest.GetResponse();
			}
			catch (WebException ex)
			{
				try
				{
					if (File.Exists(m_fullpath + ".backup"))
					{
						File.Copy(m_fullpath + ".backup", m_fullpath, overwrite: true);
					}
					CLog.Log(Constants.Log.Info, ex.Message);
				}
				catch
				{
				}
				m_isDownloaded = false;
				OnDownloaded(EventArgs.Empty);
				return;
			}
			Stream responseStream = httpWebResponse.GetResponseStream();
			BinaryReader binaryReader = new BinaryReader(responseStream);
			FileStream fileStream = File.Open(m_fullpath, FileMode.Create);
			BinaryWriter binaryWriter = new BinaryWriter(fileStream);
			byte[] buffer = new byte[1024];
			for (int num = binaryReader.Read(buffer, 0, 1024); num > 0; num = binaryReader.Read(buffer, 0, 1024))
			{
				binaryWriter.Write(buffer, 0, num);
			}
			binaryWriter.Close();
			fileStream.Close();
			binaryReader.Close();
			httpWebResponse.Close();
			CLog.Log(Constants.Log.Info, "FIL_DOWNLOADED", m_fileName, m_remoteUri);
			OnDownloaded(EventArgs.Empty);
			m_isDownloaded = true;
		}

		protected virtual void OnDownloaded(EventArgs e)
		{
			if (this.Downloaded != null)
			{
				this.Downloaded(this, e);
			}
		}

		public void GetInfo(string remoteInfoUri)
		{
			m_remoteInfoUri = remoteInfoUri;
			m_GetInfoThread = new Thread(m_GetInfo);
			m_GetInfoThread.Name = "m_GetInfo";
			m_GetInfoThread.Start();
		}

		private void m_GetInfo()
		{
			try
			{
				WebClient webClient = new WebClient();
				Stream stream = webClient.OpenRead(m_remoteInfoUri);
				StreamReader streamReader = new StreamReader(stream);
				m_information = streamReader.ReadToEnd();
				CLog.Log(Constants.Log.Info, m_information);
				stream.Close();
			}
			catch (WebException ex)
			{
				CLog.Log(Constants.Log.Info, ex.Message);
			}
		}

		public void GetInfoXML(string remoteInfoUri, string[] infoToLog, bool IsThreaded)
		{
			m_remoteInfoUri = remoteInfoUri;
			m_infoToLog = infoToLog;
			if (IsThreaded)
			{
				m_GetInfoXMLThread = new Thread(m_GetInfoXML);
				m_GetInfoXMLThread.Name = "m_GetInfoXML";
				m_GetInfoXMLThread.Start();
			}
			else
			{
				m_GetInfoXML();
			}
		}

		private void m_GetInfoXML()
		{
			//IL_0008: Unknown result type (might be due to invalid IL or missing references)
			//IL_000e: Expected O, but got Unknown
			//IL_001f: Unknown result type (might be due to invalid IL or missing references)
			//IL_0024: Unknown result type (might be due to invalid IL or missing references)
			//IL_0025: Unknown result type (might be due to invalid IL or missing references)
			//IL_0027: Unknown result type (might be due to invalid IL or missing references)
			//IL_0071: Expected I4, but got Unknown
			XmlTextReader val = null;
			try
			{
				val = new XmlTextReader(m_remoteInfoUri);
				m_myInfo = new Hashtable();
				while (((XmlReader)val).Read())
				{
					XmlNodeType nodeType = ((XmlReader)val).NodeType;
					switch (nodeType - 1)
					{
					case 0:
						m_nodeName = ((XmlReader)val).Name;
						break;
					case 2:
						if (((XmlReader)val).Value.Length > 0)
						{
							m_myInfo.Add(m_nodeName, ((XmlReader)val).Value);
						}
						break;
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
			}
			if (m_infoToLog == null)
			{
				return;
			}
			string[] infoToLog = m_infoToLog;
			foreach (string text in infoToLog)
			{
				if (text != null)
				{
					m_information = getReadInfoFromXML(text);
					if (text == "statusbar")
					{
						CLog.Log(Constants.Log.Notify, m_information);
					}
					else
					{
						CLog.Log(Constants.Log.Version, m_information);
					}
				}
			}
		}

		public string getReadInfoFromXML(string info)
		{
			m_info = info;
			try
			{
				if (m_myInfo == null || m_myInfo.Count == 0)
				{
					return "";
				}
				return m_myInfo[m_info].ToString();
			}
			catch (Exception)
			{
				return "";
			}
		}
	}
	public delegate void FileEvent(InterfaceFile file);
	public delegate void IPEvent(uint ip, ushort port);
	public delegate void SourceEvent(InterfaceClient source, string strFileHashDescarga);
	public delegate void ClientEvent(InterfaceClient client);
	public delegate void SearchEvent(InterfaceSearchedFile file, int SearchIndex);
	public delegate void EndSearchEvent(int SearchIndex);
	public delegate void LogEvent(Constants.Log importance, string strMsg);
	public delegate void ServerEvent(InterfaceServer server);
	public delegate void SearchTabEvent(int searchID, string tabName);
	public delegate void SearchProgressEvent(int progress, int searchID);
	[Serializable]
	public class InterfaceFile
	{
		public string Name;

		public string CompleteName;

		public string strHash;

		public ushort nSources;

		public ushort nValidSources;

		public ushort nTransferringSources;

		public float DownSpeed;

		public Constants.Priority DownloadPriority;

		public Constants.Priority UploadPriority;

		public uint Size;

		public uint BytesDownloaded;

		public byte Status;

		public uint RemainingBytes;

		public byte[] ChunksStatus;

		public ushort[] ChunksAvaibility;

		public ushort[] UploadChunksAvaibility;

		public SortedList Gaps;

		public SortedList RequestingBlocks;

		public decimal PercentCompleted;

		public uint CategoryID;

		public string Category;

		public uint MaxSources;
	}
	[Serializable]
	public class InterfaceClient
	{
		public string Name;

		public string DownFileName;

		public string UpFileName;

		public uint ID;

		public ushort Port;

		public uint ServerIP;

		public string Software;

		public string ModVersion;

		public uint Version;

		public uint UploadRequests;

		public uint UploadedBytes;

		public uint DownloadedBytes;

		public byte DownloadState;

		public byte UploadState;

		public DateTime LastUploadRequest;

		public DateTime QueueTime;

		public float DownloadSpeed;

		public float UploadSpeed;

		public uint DownQR;

		public uint PrevDownQR;

		public byte[] DownFileChunks;

		public byte[] UpFileChunks;

		public byte[] UserHash;

		public string WebCache;
	}
	[Serializable]
	public class InterfaceServer
	{
		public string Name;

		public string IP;

		public uint ID;

		public ushort Port;

		public DateTime LastConnection;

		public byte FailedConnections;

		public uint Users;

		public uint Files;

		public Constants.ServerPriority Priority;

		public uint LastPingTime;
	}
	[Serializable]
	public class InterfaceSearchedFile
	{
		public string Name;

		public string strFileHash;

		public uint Size;

		public uint Avaibility;

		public string Codec;

		public uint BitRate;

		public string Length;

		public Constants.SearchResultState ResultState;

		public bool Completed;

		public uint Complete;
	}
	[Serializable]
	public class GlobalStatus
	{
		public string ServerName;

		public ushort ActiveConnections;

		public uint UserID;

		public bool IsHighID;

		public uint ServerFiles;

		public uint ServerUsers;

		public float DowloadSpeed;

		public float UploadSpeed;

		public float AvgUpSpeed;

		public float AvgDownSpeed;

		public ulong SessionUpload;

		public ulong SessionDownload;

		public ulong SessionDownloadWebCache;

		public uint TotalSources;
	}
	[Serializable]
	public class InterfaceComment
	{
		public string ClientName;

		public string Comment;

		public string Rating;
	}
	[Serializable]
	public class InterfaceFileNames
	{
		public string FileName;

		public ushort nClients;
	}
	[Serializable]
	public class InterfacePreferences
	{
		public ushort TCPPort;

		public ushort UDPPort;

		public bool UseeMuleProtocol;

		public short maxServerFails;

		public bool Autoreconect;

		public float maxUploadRate;

		public float maxDownloadRate;

		public int maxConnexions;

		public int maxSources;

		public bool autoextendSearch;

		public int queueLength;

		public bool ICHEnabled;

		public bool RemoteControlEnabled;

		public bool DownloadServerMet;

		public string ServerMetUri;

		public string Language;

		public Constants.AllowViewShared AllowViewShared;

		public string UserName;

		public uint UserID;

		public bool IsHighID;

		public string[] sharedFolders;

		public string[] TempFolders;

		public int RemoteControlPort;

		public string RemoteControlPassword;

		public bool OSigEnabled;

		public bool IPFilterEnabled;

		public CompressionType CompressionMethod;

		public string[] AllowedIP;

		public bool StartNextStoppedFile;

		public bool EnableWebCache;

		public string WebCacheName;

		public ushort WebCachePort;

		public bool WebInterfaceEnabled;

		public bool TelnetInterfaceEnabled;

		public ushort TelnetInterfacePort;
	}
	[Serializable]
	public class FileStatistics
	{
		public uint SessionRequests;

		public ulong SessionUpload;

		public ulong SessionDownload;

		public ulong SessionDownloadWebCache;

		public float AvgUpSpeed;

		public float AvgDownSpeed;

		public DateTime CompletedTime;
	}
	[Serializable]
	public class InterfaceCategory
	{
		public string Name;

		public uint Color;

		public uint ID;

		public string AutoString;

		public string Folder;
	}
	[Serializable]
	public class CInterfaceGateway : MarshalByRefObject
	{
		protected internal bool apw;

		private ListDictionary m_LogList;

		public string Version => CKernel.Version;

		public event FileEvent OnNewFile;

		public event FileEvent OnNewSharedFile;

		public event FileEvent OnRemovedSharedFile;

		public event SourceEvent OnNewSource;

		public event SearchEvent OnNewSearched;

		public event SearchEvent OnModifiedSearched;

		public event ClientEvent OnNewUpload;

		public event LogEvent OnLogMessage;

		public event ServerEvent OnNewServer;

		public event EndSearchEvent OnEndSearch;

		public event IPEvent OnDeleteServer;

		public event SearchTabEvent OnNewSearchTab;

		public event SearchProgressEvent OnNewSearchProgress;

		public event SourceEvent OnNewChatMessage;

		public CInterfaceGateway()
		{
			bool flag = false;
			for (int i = 0; i <= CKernel.InterfaceGateway.Length - 1; i++)
			{
				if (CKernel.InterfaceGateway[i] == null && !flag)
				{
					CKernel.InterfaceGateway[i] = this;
					flag = true;
				}
			}
			if (flag)
			{
			}
		}

		~CInterfaceGateway()
		{
			int i = 0;
			for (; i <= CKernel.InterfaceGateway.Length - 1; i++)
			{
				if (CKernel.InterfaceGateway[i] == this)
				{
					CKernel.InterfaceGateway[i] = null;
				}
			}
		}

		public override object InitializeLifetimeService()
		{
			return null;
		}

		public virtual void SubmitOnNewFile(InterfaceFile file)
		{
			if (this.OnNewFile != null)
			{
				this.OnNewFile(file);
			}
		}

		public virtual void SubmitOnNewSharedFile(InterfaceFile file)
		{
			if (this.OnNewSharedFile != null)
			{
				this.OnNewSharedFile(file);
			}
		}

		public virtual void SubmitOnRemovedSharedFile(InterfaceFile file)
		{
			if (this.OnRemovedSharedFile != null)
			{
				this.OnRemovedSharedFile(file);
			}
		}

		public virtual void SubmitOnNewSource(InterfaceClient source, string strFileHashDescarga)
		{
			if (this.OnNewSource != null)
			{
				this.OnNewSource(source, strFileHashDescarga);
			}
		}

		public virtual void SubmitOnNewSearched(InterfaceSearchedFile file, int SearchIndex)
		{
			if (this.OnNewSearched != null)
			{
				this.OnNewSearched(file, SearchIndex);
			}
		}

		public virtual void SubmitOnEndSearch(int SearchIndex)
		{
			if (this.OnEndSearch != null)
			{
				this.OnEndSearch(SearchIndex);
			}
		}

		public virtual void SubmitOnModifiedSearched(InterfaceSearchedFile file, int SearchIndex)
		{
			if (this.OnModifiedSearched != null)
			{
				this.OnModifiedSearched(file, SearchIndex);
			}
		}

		public virtual void SubmitOnNewUpload(InterfaceClient client)
		{
			if (this.OnNewUpload != null)
			{
				this.OnNewUpload(client);
			}
		}

		public virtual void SubmitOnLogMessage(Constants.Log importance, string strMsg)
		{
			if (this.OnLogMessage != null)
			{
				if (m_LogList != null && m_LogList.Count > 0)
				{
					lock (m_LogList.SyncRoot)
					{
						foreach (object log in m_LogList)
						{
							DictionaryEntry dictionaryEntry = (DictionaryEntry)log;
							this.OnLogMessage((Constants.Log)dictionaryEntry.Value, (string)dictionaryEntry.Key);
						}
						m_LogList.Clear();
					}
				}
				this.OnLogMessage(importance, strMsg);
			}
			else
			{
				if (m_LogList == null)
				{
					m_LogList = new ListDictionary();
				}
				if (!m_LogList.Contains(strMsg))
				{
					m_LogList.Add(strMsg, importance);
				}
			}
		}

		internal virtual void SubmitOnNewServer(CServer server)
		{
			if (this.OnNewServer != null)
			{
				this.OnNewServer(ServerToInterfaceServer(server));
			}
		}

		internal virtual void SubmitOnDeleteServer(uint ip, ushort port)
		{
			if (this.OnDeleteServer != null)
			{
				this.OnDeleteServer(ip, port);
			}
		}

		internal virtual void SubmitOnNewSearchTab(int searchID, string tabName)
		{
			if (this.OnNewSearchTab != null)
			{
				this.OnNewSearchTab(searchID, tabName);
			}
		}

		internal virtual void SubmitOnNewSearchProgress(int progressPerCent, int searchID)
		{
			if (this.OnNewSearchProgress != null)
			{
				this.OnNewSearchProgress(progressPerCent, searchID);
			}
		}

		internal virtual void SubmitOnNewChatMessage(CClient client, string message)
		{
			if (this.OnNewChatMessage != null)
			{
				this.OnNewChatMessage(ClientToInterfaceClient(client), message);
			}
		}

		private int ByteCompare(byte[] b1, byte[] b2)
		{
			for (int i = 0; i < b1.Length; i++)
			{
				if (b1[i] < b2[i])
				{
					return -1;
				}
				if (b1[i] > b2[i])
				{
					return 1;
				}
			}
			return 0;
		}

		public bool CheckPw(string cpw)
		{
			MD5 mD = MD5.Create();
			byte[] array = null;
			string text = cpw;
			array = new byte[text.Length];
			for (int i = 0; i < text.Length; i++)
			{
				array[i] = Convert.ToByte(text[i]);
			}
			byte[] hash = mD.ComputeHash(array);
			cpw = CKernel.HashToString(hash);
			if (cpw == CKernel.Preferences.GetString("RemotePassword"))
			{
				apw = true;
				return true;
			}
			return false;
		}

		internal void NewFile(InterfaceFile file)
		{
			if (apw && file != null)
			{
				SubmitOnNewFile(file);
			}
		}

		internal void NewSharedFile(InterfaceFile file)
		{
			if (apw && file != null)
			{
				SubmitOnNewSharedFile(file);
			}
		}

		internal void RemovedSharedFile(InterfaceFile file)
		{
			if (apw && file != null)
			{
				SubmitOnRemovedSharedFile(file);
			}
		}

		public void NewLogMessage(Constants.Log importance, string strMsg)
		{
			if (apw)
			{
				SubmitOnLogMessage(importance, strMsg);
			}
		}

		internal void NewSource(InterfaceClient client, string strDownFileHash)
		{
			if (apw && client != null)
			{
				SubmitOnNewSource(client, strDownFileHash);
			}
		}

		internal void NewUpload(InterfaceClient client)
		{
			if (apw && client != null)
			{
				SubmitOnNewUpload(client);
			}
		}

		internal void NewFileFound(InterfaceSearchedFile filefound, int searchID)
		{
			if (apw && filefound != null)
			{
				SubmitOnNewSearched(filefound, searchID);
			}
		}

		internal void SearchEnded(int searchID)
		{
			if (apw)
			{
				SubmitOnEndSearch(searchID);
			}
		}

		internal void SearchFileModified(InterfaceSearchedFile filefound, int searchID)
		{
			if (apw && filefound != null)
			{
				SubmitOnModifiedSearched(filefound, searchID);
			}
		}

		public InterfaceFile GetDownloadFile(string Hash)
		{
			if (apw)
			{
				CElement element = CKernel.FilesList[CKernel.StringToHash(Hash)];
				return FileToInterfaceFile(element);
			}
			return null;
		}

		private InterfaceComment CommentToInterfaceComment(CedonkeyComment Comment)
		{
			InterfaceComment interfaceComment = new InterfaceComment();
			interfaceComment.ClientName = Comment.userName;
			interfaceComment.Comment = Comment.strComment;
			interfaceComment.Rating = Comment.rating.ToString();
			return interfaceComment;
		}

		public InterfaceComment[] GetComments(string strFileHash)
		{
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
			if (cElement == null)
			{
				return null;
			}
			InterfaceComment interfaceComment = null;
			int num = 0;
			if (cElement.File != null && cElement.File.Comment != null && cElement.File.Comment.Length > 0)
			{
				interfaceComment = new InterfaceComment();
				interfaceComment.ClientName = CKernel.Preferences.GetString("UserName");
				interfaceComment.Rating = "";
				interfaceComment.Comment = cElement.File.Comment;
				num = 1;
			}
			if (cElement.Comments != null && cElement.Comments.Count > 0)
			{
				num += cElement.Comments.Count;
			}
			if (num == 0)
			{
				return null;
			}
			InterfaceComment[] array = new InterfaceComment[num];
			int num2 = 0;
			if (interfaceComment != null)
			{
				array[0] = interfaceComment;
				num2++;
			}
			if (cElement.Comments != null && cElement.Comments.Count > 0)
			{
				foreach (CedonkeyComment comment in cElement.Comments)
				{
					array[num2] = CommentToInterfaceComment(comment);
					num2++;
				}
			}
			return array;
		}

		internal InterfaceFile FileToInterfaceFile(CElement Element)
		{
			if (apw)
			{
				if (Element == null)
				{
					return null;
				}
				InterfaceFile interfaceFile = new InterfaceFile();
				interfaceFile.Name = Element.File.FileName;
				interfaceFile.CompleteName = Element.File.CompleteName;
				interfaceFile.Size = Element.File.FileSize;
				interfaceFile.BytesDownloaded = Element.File.Transferred;
				interfaceFile.RemainingBytes = Element.File.GetRemainingBytes();
				interfaceFile.Status = (byte)Element.File.FileStatus;
				interfaceFile.ChunksStatus = Element.File.InterfaceChunkStatus;
				interfaceFile.UploadPriority = Element.File.UpPriority;
				interfaceFile.DownloadPriority = Element.File.DownPriority;
				interfaceFile.Gaps = Element.File.Gaps;
				interfaceFile.RequestingBlocks = Element.File.RequestingBlocks;
				interfaceFile.UploadChunksAvaibility = Element.Statistics.UploadAvaibility;
				if (interfaceFile.ChunksStatus.Length == 0)
				{
					interfaceFile.ChunksStatus = new byte[CHash.GetChunksCount(Element.File.FileSize)];
					for (int i = 0; i < interfaceFile.ChunksStatus.Length; i++)
					{
						interfaceFile.ChunksStatus[i] = 0;
					}
				}
				interfaceFile.MaxSources = Element.File.MaxSourcesInt;
				if (Element.SourcesList != null)
				{
					interfaceFile.nSources = (ushort)Element.SourcesList.Count();
					interfaceFile.DownSpeed = Element.SourcesList.GetDownloadSpeed();
					interfaceFile.ChunksAvaibility = Element.SourcesList.GetChunksAvaibility();
					interfaceFile.nValidSources = Element.SourcesList.GetUsableClients();
					interfaceFile.nTransferringSources = Element.SourcesList.GetDownloadingClients();
				}
				else
				{
					interfaceFile.DownSpeed = 0f;
					interfaceFile.nSources = 0;
				}
				interfaceFile.strHash = CKernel.HashToString(Element.File.FileHash);
				if (interfaceFile.Size != 0)
				{
					interfaceFile.PercentCompleted = (decimal)(interfaceFile.Size - interfaceFile.RemainingBytes) / (decimal)interfaceFile.Size;
				}
				else
				{
					interfaceFile.PercentCompleted = 0m;
				}
				interfaceFile.CategoryID = Element.File.CategoryID;
				if (Element.File.FileStatus != Protocol.FileState.Complete)
				{
					interfaceFile.Category = CKernel.CategoriesList[Element.File.CategoryID];
				}
				else
				{
					interfaceFile.Category = "";
				}
				return interfaceFile;
			}
			return null;
		}

		public InterfaceFile[] GetDownloadFileList()
		{
			if (apw)
			{
				InterfaceFile[] array = new InterfaceFile[CKernel.FilesList.Count];
				int num = 0;
				lock (CKernel.FilesList.Values.SyncRoot)
				{
					foreach (CElement value in CKernel.FilesList.Values)
					{
						if (!value.File.Completed)
						{
							array[num] = new InterfaceFile();
							array[num] = FileToInterfaceFile(value);
							num++;
						}
					}
					return array;
				}
			}
			return null;
		}

		public SFriend[] GetFriends()
		{
			if (apw)
			{
				SFriend[] array = new SFriend[CKernel.FriendsList.List.Count];
				for (int i = 0; i != CKernel.FriendsList.List.Count; i++)
				{
					ref SFriend reference = ref array[i];
					reference = (SFriend)CKernel.FriendsList.List[i];
				}
				return array;
			}
			return null;
		}

		public sFileDetails GetFileDetails(string strFileHash)
		{
			sFileDetails sFileDetails2 = default(sFileDetails);
			if (apw)
			{
				return CKernel.FilesList[CKernel.StringToHash(strFileHash)]?.File.Details ?? sFileDetails2;
			}
			return sFileDetails2;
		}

		public FileStatistics GetFileStatistics(string strFileHash)
		{
			FileStatistics fileStatistics = new FileStatistics();
			if (apw)
			{
				CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
				if (cElement == null)
				{
					return fileStatistics;
				}
				fileStatistics.SessionRequests = cElement.Statistics.SessionRequests;
				fileStatistics.SessionDownload = cElement.Statistics.SessionDownload;
				fileStatistics.SessionDownloadWebCache = cElement.Statistics.SessionDownloadWebCache;
				fileStatistics.SessionUpload = cElement.Statistics.SessionUpload;
				fileStatistics.AvgDownSpeed = cElement.Statistics.GetAvgDown();
				fileStatistics.AvgUpSpeed = cElement.Statistics.GetAvgUp();
				fileStatistics.CompletedTime = cElement.Statistics.TimeCompleted;
			}
			return fileStatistics;
		}

		public InterfaceFile[] GetSharedFileList()
		{
			if (apw)
			{
				InterfaceFile[] array = new InterfaceFile[CKernel.FilesList.Count];
				int num = 0;
				lock (CKernel.FilesList.Values.SyncRoot)
				{
					foreach (CElement value in CKernel.FilesList.Values)
					{
						if (!value.File.Empty)
						{
							array[num] = new InterfaceFile();
							array[num] = FileToInterfaceFile(value);
							num++;
						}
					}
					return array;
				}
			}
			return null;
		}

		public InterfaceClient[] GetFileSources(string strFileHash)
		{
			if (apw)
			{
				CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
				if (cElement == null || cElement.SourcesList == null || cElement.SourcesList.Count() == 0)
				{
					return null;
				}
				InterfaceClient[] array = new InterfaceClient[cElement.SourcesList.Count()];
				int num = 0;
				lock (cElement.SourcesList.SyncRoot())
				{
					foreach (CClient sources in cElement.SourcesList)
					{
						array[num] = ClientToInterfaceClient(sources);
						num++;
					}
					return array;
				}
			}
			return null;
		}

		public InterfaceClient[] GetQueuedSourcesList(byte[] fileHashFilter)
		{
			if (apw)
			{
				ArrayList arrayList = new ArrayList();
				lock (CKernel.Queue.List.SyncRoot)
				{
					foreach (CClient item in CKernel.Queue.List)
					{
						if (fileHashFilter == null || CKernel.SameHash(ref fileHashFilter, ref item.UploadElement.File.FileHash))
						{
							arrayList.Add(ClientToInterfaceClient(item));
						}
					}
				}
				InterfaceClient[] array = new InterfaceClient[arrayList.Count];
				for (int i = 0; i < arrayList.Count; i++)
				{
					array[i] = (InterfaceClient)arrayList[i];
				}
				return array;
			}
			return null;
		}

		public InterfaceClient[] GetUploadingSources()
		{
			if (apw)
			{
				InterfaceClient[] array = new InterfaceClient[CKernel.Queue.UploadList.Count];
				int num = 0;
				{
					foreach (CClient upload in CKernel.Queue.UploadList)
					{
						array[num] = ClientToInterfaceClient(upload);
						num++;
					}
					return array;
				}
			}
			return null;
		}

		public InterfaceFileNames[] GetFileNamesList(string strFileHash)
		{
			if (!apw)
			{
				return null;
			}
			Hashtable hashtable = new Hashtable();
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
			if (cElement == null || cElement.SourcesList == null || cElement.SourcesList.Count() == 0)
			{
				return null;
			}
			ushort num = 0;
			lock (cElement.SourcesList.SyncRoot())
			{
				foreach (CClient sources in cElement.SourcesList)
				{
					if (sources.ClientFileName.Length > 0)
					{
						if (hashtable.ContainsKey(sources.ClientFileName))
						{
							num = (ushort)hashtable[sources.ClientFileName];
							hashtable[sources.ClientFileName] = ++num;
						}
						else
						{
							hashtable[sources.ClientFileName] = (ushort)1;
						}
					}
				}
			}
			InterfaceFileNames[] array = new InterfaceFileNames[hashtable.Count];
			num = 0;
			foreach (string key in hashtable.Keys)
			{
				array[num] = new InterfaceFileNames();
				array[num].FileName = key;
				array[num].nClients = (ushort)hashtable[key];
				num++;
			}
			return array;
		}

		internal InterfaceServer ServerToInterfaceServer(CServer server)
		{
			InterfaceServer interfaceServer = new InterfaceServer();
			interfaceServer.Name = server.Name;
			interfaceServer.IP = new IPAddress(server.IP).ToString();
			interfaceServer.ID = server.IP;
			interfaceServer.Files = server.Files;
			interfaceServer.LastPingTime = server.LastPingTime;
			interfaceServer.Port = server.Port;
			ref DateTime lastConnection = ref interfaceServer.LastConnection;
			lastConnection = new DateTime(server.LastConnection);
			interfaceServer.Users = server.Users;
			interfaceServer.FailedConnections = (byte)server.Fails;
			interfaceServer.Priority = server.Priority;
			return interfaceServer;
		}

		public InterfaceServer GetServer(uint ID)
		{
			CServer cServer = CKernel.ServersList[ID, 0];
			if (cServer == null)
			{
				return null;
			}
			return ServerToInterfaceServer(cServer);
		}

		public InterfaceServer[] GetServerList()
		{
			if (apw)
			{
				InterfaceServer[] array = new InterfaceServer[CKernel.ServersList.Count];
				int num = 0;
				{
					foreach (CServer servers in CKernel.ServersList)
					{
						array[num] = ServerToInterfaceServer(servers);
						num++;
					}
					return array;
				}
			}
			return null;
		}

		internal InterfaceClient ClientToInterfaceClient(CClient Client)
		{
			if (apw)
			{
				InterfaceClient interfaceClient = new InterfaceClient();
				interfaceClient.Name = Client.UserName;
				interfaceClient.DownFileName = Client.ClientFileName;
				if (Client.UploadElement != null && Client.UploadElement.File != null)
				{
					interfaceClient.UpFileName = Client.UploadElement.File.FileName;
				}
				else
				{
					interfaceClient.UpFileName = "";
				}
				interfaceClient.ID = Client.UserID;
				interfaceClient.Port = Client.Port;
				interfaceClient.ServerIP = Client.ServerIP;
				interfaceClient.Software = Client.Software;
				interfaceClient.ModVersion = Client.ModVersion;
				interfaceClient.Version = Client.Version;
				interfaceClient.DownloadState = (byte)Client.DownloadState;
				if (interfaceClient.DownloadState == 1 && Client.IsDownloadingFromWebCache)
				{
					interfaceClient.DownloadState += 100;
				}
				interfaceClient.UploadState = (byte)Client.UploadState;
				if (interfaceClient.UploadState == 4 && Client.IsUploadingToWebCache)
				{
					interfaceClient.UploadState += 100;
				}
				interfaceClient.UploadRequests = Client.UploadRequests;
				interfaceClient.UploadedBytes = Client.UploadedBytes;
				interfaceClient.DownloadedBytes = Client.DownloadedBytes;
				interfaceClient.LastUploadRequest = Client.LastUploadRequest;
				interfaceClient.QueueTime = Client.QueueInTime;
				interfaceClient.DownloadSpeed = (float)Math.Round(Client.DownloadSpeed / 1024f, 1);
				interfaceClient.UploadSpeed = Client.UploadSpeed;
				interfaceClient.DownQR = Client.QRDownload;
				if (Client.QRDownloadPrev == 0)
				{
					interfaceClient.PrevDownQR = interfaceClient.DownQR;
				}
				else
				{
					interfaceClient.PrevDownQR = Client.QRDownloadPrev;
				}
				if (Client.DownFileChunks != null)
				{
					interfaceClient.DownFileChunks = (byte[])Client.DownFileChunks.Clone();
				}
				else
				{
					interfaceClient.DownFileChunks = null;
				}
				if (interfaceClient.DownFileChunks != null)
				{
					int downloadingChunk = Client.DownloadingChunk;
					if (downloadingChunk >= 0 && downloadingChunk < interfaceClient.DownFileChunks.Length)
					{
						interfaceClient.DownFileChunks[Client.DownloadingChunk] = 4;
					}
				}
				interfaceClient.UpFileChunks = Client.UpFileChunks;
				interfaceClient.UserHash = Client.UserHash;
				if (Client.SupportsWebCache)
				{
					interfaceClient.WebCache = Client.WebCacheName;
					if (interfaceClient.WebCache.Length == 0)
					{
						interfaceClient.WebCache = "not configured";
					}
				}
				return interfaceClient;
			}
			return null;
		}

		public InterfaceClient GetClient(uint ID, ushort Port, uint ServerIP, byte[] ClientHash)
		{
			if (apw)
			{
				CClient client = CKernel.ClientsList.GetClient(ID, Port, ServerIP, ClientHash);
				if (client != null)
				{
					InterfaceClient interfaceClient = new InterfaceClient();
					return ClientToInterfaceClient(client);
				}
				return null;
			}
			return null;
		}

		public InterfaceClient GetUploadClient(uint ID, ushort Port, uint ServerIP, byte[] ClientHash)
		{
			if (apw)
			{
				CClient uploadingSource = CKernel.Queue.GetUploadingSource(ID, Port, ServerIP, ClientHash);
				if (uploadingSource != null)
				{
					InterfaceClient interfaceClient = new InterfaceClient();
					return ClientToInterfaceClient(uploadingSource);
				}
				return null;
			}
			return null;
		}

		public InterfaceClient GetDownloadClient(uint ID, ushort Port, uint ServerIP, byte[] ClientHash, string strDownFileHash)
		{
			if (apw)
			{
				CElement cElement = CKernel.FilesList[CKernel.StringToHash(strDownFileHash)];
				if (cElement == null || cElement.SourcesList == null)
				{
					return null;
				}
				CClient source = cElement.SourcesList.GetSource(ID, Port, ServerIP, ClientHash);
				if (source == null)
				{
					return null;
				}
				InterfaceClient interfaceClient = new InterfaceClient();
				return ClientToInterfaceClient(source);
			}
			return null;
		}

		public void RequestSharedList(uint ID, ushort Port, uint ServerIP, byte[] ClientHash)
		{
			if (apw)
			{
				CKernel.ClientsList.GetClient(ID, Port, ServerIP, ClientHash)?.RequestSharedList();
			}
		}

		public void SendChatMessage(uint ID, ushort Port, uint ServerIP, byte[] ClientHash, string message)
		{
			if (apw)
			{
				CKernel.ClientsList.GetClient(ID, Port, ServerIP, ClientHash)?.SendChatMessage(message);
			}
		}

		public void AddFriend(uint ID, ushort Port, uint ServerIP, byte[] ClientHash, ushort ServerPort, string OurName, string Name, string Software, uint Version, bool friendSlot)
		{
			if (apw)
			{
				CKernel.FriendsList.Add(ID, Port, ServerIP, ClientHash, ServerPort, OurName, Name, Software, Version);
			}
		}

		public void ChangeFriendSlotAssigned(uint ID, byte[] ClientHash, ushort Port, bool assigned)
		{
			if (apw)
			{
				CKernel.FriendsList.ChangeFriendSlotAssigned(ID, ClientHash, Port, assigned);
			}
		}

		public void DeleteFriend(byte[] ClientHash, uint ID, ushort Port)
		{
			if (apw)
			{
				CKernel.FriendsList.Delete(ClientHash, ID, Port);
			}
		}

		public void DeleteFile(string strFileHash)
		{
			if (apw)
			{
				CKernel.FilesList.DeleteFile(strFileHash);
			}
		}

		public GlobalStatus GetGlobalStatus()
		{
			if (apw)
			{
				GlobalStatus globalStatus = new GlobalStatus();
				if (CKernel.ServersList.ActiveServer != null)
				{
					globalStatus.ServerName = CKernel.ServersList.ActiveServer.Name;
					globalStatus.ServerFiles = CKernel.ServersList.ActiveServer.Files;
					globalStatus.ServerUsers = CKernel.ServersList.ActiveServer.Users;
				}
				else
				{
					globalStatus.ServerName = CKernel.Globalization["SRV_DISCONNECTED"];
					globalStatus.ServerFiles = 0u;
					globalStatus.ServerUsers = 0u;
				}
				if (CKernel.ServersList.ActiveServer != null)
				{
					globalStatus.UserID = CKernel.ServersList.ActiveServer.UserID;
					globalStatus.IsHighID = CKernel.ServersList.ActiveServer.IsHighID;
				}
				else
				{
					globalStatus.UserID = 0u;
				}
				globalStatus.ActiveConnections = (ushort)CKernel.ConnectionsList.Count();
				globalStatus.DowloadSpeed = CKernel.FilesList.GlobalDownSpeed;
				globalStatus.UploadSpeed = CKernel.Queue.GetUploadSpeed();
				globalStatus.AvgDownSpeed = (float)Math.Round(CKernel.GlobalStatistics.GetAvgDown(), 1);
				globalStatus.AvgUpSpeed = (float)Math.Round(CKernel.GlobalStatistics.GetAvgUp(), 1);
				globalStatus.SessionDownload = CKernel.GlobalStatistics.GetSesionDown();
				globalStatus.SessionUpload = CKernel.GlobalStatistics.GetSessionUp();
				globalStatus.SessionDownloadWebCache = CKernel.GlobalStatistics.GetSesionDownWebCache();
				globalStatus.TotalSources = CKernel.FilesList.TotalSources;
				return globalStatus;
			}
			return null;
		}

		public void ConnectToaServer()
		{
			if (apw)
			{
				CKernel.ServersList.ConnectToAnyServer();
			}
		}

		public bool ConnectToServer(uint ip, ushort port)
		{
			if (apw)
			{
				return CKernel.ServersList.ConnectToServer(ip, port);
			}
			return false;
		}

		public bool DeleteServer(uint ip, ushort port)
		{
			if (apw)
			{
				return CKernel.ServersList.Remove(ip, port);
			}
			return false;
		}

		public void SetServerPriority(uint ip, ushort port, Constants.ServerPriority priority)
		{
			if (apw)
			{
				CKernel.ServersList.SetServerPriority(ip, port, priority);
			}
		}

		public void DownloadFile(InterfaceSearchedFile file, int SearchIndex)
		{
			if (!apw)
			{
				return;
			}
			DownloadElink("ed2k://|file|" + file.Name + "|" + file.Size + "|" + file.strFileHash + "|/", stopped: false);
			if (CKernel.Searchs.Count == 0 || CKernel.Searchs[SearchIndex] == null)
			{
				foreach (CSearcher value in CKernel.Searchs.Values)
				{
					foreach (CFileFound value2 in ((Hashtable)value.Clone()).Values)
					{
						if (value2.Hash == file.strFileHash)
						{
							value2.AddSourcesToFile();
						}
					}
				}
				return;
			}
			CSearcher cSearcher2 = (CSearcher)CKernel.Searchs[SearchIndex];
			foreach (CFileFound value3 in ((Hashtable)cSearcher2.Clone()).Values)
			{
				if (value3.Hash == file.strFileHash)
				{
					if (value3.ResultState == Constants.SearchResultState.New)
					{
						value3.ResultState = Constants.SearchResultState.AlreadyDownloading;
					}
					value3.AddSourcesToFile();
					CKernel.SearchFileModified(value3, SearchIndex);
				}
			}
		}

		public void DownloadElink(string elink, bool stopped)
		{
			if (!apw)
			{
				return;
			}
			CLinks cLinks = new CLinks(elink);
			if (cLinks.IsFileLink)
			{
				CKernel.FilesList.AddFile(cLinks.FileName, cLinks.FileSize, cLinks.FileHash, cLinks.Clients);
				if (stopped)
				{
					CKernel.FilesList.StopFile(cLinks.FileHash);
				}
			}
			else if (cLinks.IsServerLink)
			{
				CKernel.ServersList.Add(cLinks.ServerIP, cLinks.ServerPort);
			}
			else
			{
				CLog.Log(Constants.Log.Notify, "LNK_INVALID", elink);
			}
		}

		public void DownloadServerList(string uri)
		{
			if (apw)
			{
				CKernel.httpDownload.DownloadFile(uri, "", "server.met", IsThreaded: true);
			}
		}

		public void StartKernel()
		{
			CKernel.StartKernel();
		}

		public void CloseKernel()
		{
			if (apw)
			{
				CKernel.CloseKernel();
			}
		}

		public void Search(int searchID, string condition, bool matchAnyWords, string type, uint maxSize, uint minSize, uint avaibility, string exclude)
		{
			if (apw)
			{
				CKernel.NewSearch(searchID, condition, matchAnyWords, type, maxSize, minSize, avaibility, exclude);
			}
		}

		public void ExtendSearch(int SearchIndex)
		{
			if (apw)
			{
				CKernel.ExtendSearch(SearchIndex);
			}
		}

		internal InterfaceSearchedFile FileFountToInterfaceFileFound(CFileFound file)
		{
			if (apw)
			{
				InterfaceSearchedFile interfaceSearchedFile = new InterfaceSearchedFile();
				interfaceSearchedFile = new InterfaceSearchedFile();
				interfaceSearchedFile.Name = file.Name;
				interfaceSearchedFile.Size = file.Size;
				interfaceSearchedFile.strFileHash = file.Hash;
				interfaceSearchedFile.Avaibility = file.Avaibility;
				interfaceSearchedFile.ResultState = file.ResultState;
				interfaceSearchedFile.Codec = file.Codec;
				interfaceSearchedFile.Length = file.Length;
				interfaceSearchedFile.BitRate = file.BitRate;
				interfaceSearchedFile.Completed = file.Complete;
				interfaceSearchedFile.Complete = file.nComplete;
				return interfaceSearchedFile;
			}
			return null;
		}

		public void CancelSearch(int SearchIndex)
		{
			if (apw)
			{
				if (SearchIndex < 0)
				{
					SearchIndex = CKernel.Searchs.Count - 1;
				}
				if (CKernel.Searchs.Count != 0 && CKernel.Searchs[SearchIndex] != null)
				{
					((CSearcher)CKernel.Searchs[SearchIndex])?.CancelSearch();
				}
			}
		}

		public void DeleteSearch(int searchID)
		{
			if (apw)
			{
				CKernel.DeleteSearch(searchID);
			}
		}

		public InterfaceSearchedFile[] GetSearch(int SearchIndex)
		{
			if (apw)
			{
				if (SearchIndex < 0)
				{
					SearchIndex = CKernel.Searchs.Count - 1;
				}
				if (CKernel.Searchs.Count == 0 || CKernel.Searchs.Count <= SearchIndex)
				{
					return null;
				}
				CSearcher cSearcher = (CSearcher)CKernel.Searchs[SearchIndex];
				InterfaceSearchedFile[] array = new InterfaceSearchedFile[cSearcher.Count];
				int num = 0;
				lock (CKernel.Searchs[SearchIndex])
				{
					foreach (CFileFound value in cSearcher.Values)
					{
						array[num] = FileFountToInterfaceFileFound(value);
						num++;
					}
					return array;
				}
			}
			return null;
		}

		public InterfacePreferences GetConfig()
		{
			InterfacePreferences interfacePreferences = new InterfacePreferences();
			interfacePreferences.autoextendSearch = CKernel.Preferences.GetBool("AutoExtendSearch");
			interfacePreferences.Autoreconect = CKernel.Preferences.GetBool("AutoReconnect");
			interfacePreferences.ICHEnabled = CKernel.Preferences.GetBool("ICHEnabled");
			interfacePreferences.maxConnexions = CKernel.Preferences.GetInt("MaxConnections");
			interfacePreferences.maxDownloadRate = CKernel.Preferences.GetFloat("MaxDownloadRate");
			interfacePreferences.maxServerFails = CKernel.Preferences.GetShort("MaxServerFails");
			interfacePreferences.maxSources = CKernel.Preferences.GetInt("MaxSourcesPerFile");
			interfacePreferences.maxUploadRate = CKernel.Preferences.GetFloat("MaxUploadRate");
			interfacePreferences.queueLength = CKernel.Preferences.GetInt("QueueLength");
			interfacePreferences.sharedFolders = CKernel.Preferences.GetStringArray("SharedFolders");
			interfacePreferences.TempFolders = CKernel.Preferences.GetStringArray("TempFolders");
			interfacePreferences.UDPPort = CKernel.Preferences.GetUShort("UDPPort");
			interfacePreferences.TCPPort = CKernel.Preferences.GetUShort("TCPPort");
			interfacePreferences.UseeMuleProtocol = CKernel.Preferences.GetBool("UseEmuleProtocol");
			interfacePreferences.UserName = CKernel.Preferences.GetString("UserName");
			interfacePreferences.UserID = CKernel.Preferences.GetUInt("ID");
			interfacePreferences.RemoteControlEnabled = CKernel.Preferences.GetBool("RemoteControlEnabled");
			interfacePreferences.DownloadServerMet = CKernel.Preferences.GetBool("DownloadServerMet");
			interfacePreferences.ServerMetUri = CKernel.Preferences.GetString("ServerMetUri");
			interfacePreferences.Language = CKernel.Preferences.GetString("Language");
			interfacePreferences.AllowViewShared = (Constants.AllowViewShared)CKernel.Preferences.GetEnum("AllowViewShared", Constants.AllowViewShared.Nobody);
			interfacePreferences.RemoteControlPort = CKernel.Preferences.GetInt("RemoteControlPort");
			interfacePreferences.RemoteControlPassword = "*****";
			interfacePreferences.OSigEnabled = CKernel.Preferences.GetBool("OSigEnabled");
			interfacePreferences.IPFilterEnabled = CKernel.Preferences.GetBool("IPFilterEnabled");
			interfacePreferences.StartNextStoppedFile = CKernel.Preferences.GetBool("StartNextStoppedFile");
			interfacePreferences.EnableWebCache = CKernel.Preferences.GetBool("WebCacheEnabled");
			interfacePreferences.WebCacheName = CKernel.Preferences.GetString("WebCacheProxy");
			interfacePreferences.WebCachePort = CKernel.Preferences.GetUShort("WebCacheProxyPort");
			interfacePreferences.WebInterfaceEnabled = CKernel.Preferences.GetBool("WebInterfaceEnabled");
			interfacePreferences.TelnetInterfaceEnabled = CKernel.Preferences.GetBool("TelnetInterfaceEnabled");
			interfacePreferences.TelnetInterfacePort = CKernel.Preferences.GetUShort("TelnetInterfacePort");
			if (interfacePreferences.UserID > 16777216)
			{
				interfacePreferences.IsHighID = true;
			}
			else
			{
				interfacePreferences.IsHighID = false;
			}
			interfacePreferences.AllowedIP = CKernel.Preferences.GetStringArray("AllowedIP");
			interfacePreferences.CompressionMethod = (CompressionType)CKernel.Preferences.GetEnum("CompressionMethod", CompressionType.Zip);
			return interfacePreferences;
		}

		public void SetConfig(InterfacePreferences config)
		{
			CKernel.Preferences.SetProperty("AutoExtendSearch", config.autoextendSearch);
			CKernel.Preferences.SetProperty("AutoReconnect", config.Autoreconect);
			CKernel.Preferences.SetProperty("ICHEnabled", config.ICHEnabled);
			CKernel.Preferences.SetProperty("MaxConnections", config.maxConnexions);
			CKernel.Preferences.SetProperty("MaxServerFails", config.maxServerFails);
			CKernel.Preferences.SetProperty("MaxSourcesPerFile", config.maxSources);
			CKernel.Preferences.SetProperty("MaxUploadRate", config.maxUploadRate);
			CKernel.Preferences.SetProperty("MaxDownloadRate", config.maxDownloadRate);
			ArrayList arrayList = new ArrayList(config.sharedFolders);
			ArrayList arrayList2 = new ArrayList();
			int num = 0;
			foreach (string item in arrayList)
			{
				if (num > 0)
				{
					string path = item;
					if (item.Length > 0 && item[0] == '+')
					{
						path = item.Substring(1);
					}
					if (Directory.Exists(path))
					{
						arrayList2.Add(item);
					}
				}
				else
				{
					arrayList2.Add(item);
				}
				num++;
			}
			CKernel.Preferences.SetProperty("SharedFolders", arrayList2.ToArray(typeof(string)) as string[]);
			arrayList = new ArrayList(config.TempFolders);
			arrayList2 = new ArrayList();
			foreach (string item2 in arrayList)
			{
				if (item2.Length != 0)
				{
					string path2 = item2;
					if (item2[0] == '+')
					{
						path2 = item2.Substring(1);
					}
					if (Directory.Exists(path2))
					{
						arrayList2.Add(item2);
					}
				}
			}
			CKernel.Preferences.SetProperty("TempFolders", arrayList2.ToArray(typeof(string)) as string[]);
			CKernel.Preferences.SetProperty("UDPPort", config.UDPPort);
			CKernel.Preferences.SetProperty("TCPPort", config.TCPPort);
			CKernel.Preferences.SetProperty("UseEmuleProtocol", config.UseeMuleProtocol);
			CKernel.Preferences.SetProperty("UserName", (config.UserName.Length == 0) ? "http://www.lphant.com" : config.UserName);
			CKernel.Preferences.SetProperty("RemoteControlEnabled", config.RemoteControlEnabled);
			CKernel.Preferences.SetProperty("DownloadServerMet", config.DownloadServerMet);
			CKernel.Preferences.SetProperty("ServerMetUri", config.ServerMetUri);
			CKernel.Preferences.SetProperty("Language", config.Language);
			CKernel.Preferences.SetProperty("AllowViewShared", config.AllowViewShared);
			CKernel.Preferences.SetProperty("UseEmuleProtocol", true);
			CKernel.Preferences.SetProperty("AutoExtendSearch", true);
			CKernel.Preferences.SetProperty("RemoteControlPort", config.RemoteControlPort);
			if (config.RemoteControlPassword != "*****")
			{
				CKernel.Preferences.SetProperty("RemotePassword", config.RemoteControlPassword);
			}
			CKernel.Preferences.SetProperty("OSigEnabled", config.OSigEnabled);
			CKernel.Preferences.SetProperty("IPFilterEnabled", config.IPFilterEnabled);
			CKernel.Preferences.SetProperty("CompressionMethod", config.CompressionMethod);
			CKernel.Preferences.SetProperty("AllowedIP", config.AllowedIP);
			CKernel.Preferences.SetProperty("StartNextStoppedFile", config.StartNextStoppedFile);
			CKernel.Preferences.SetProperty("WebCacheEnabled", config.EnableWebCache);
			CKernel.Preferences.SetProperty("WebCacheProxy", config.WebCacheName);
			CKernel.Preferences.SetProperty("WebCacheProxyPort", config.WebCachePort);
			CKernel.Preferences.SetProperty("WebInterfaceEnabled", config.WebInterfaceEnabled);
			CKernel.Preferences.SetProperty("QueueLength", config.queueLength);
			CKernel.Preferences.SetProperty("TelnetInterfaceEnabled", config.TelnetInterfaceEnabled);
			CKernel.Preferences.SetProperty("TelnetInterfacePort", config.TelnetInterfacePort);
			CKernel.Preferences.SaveProperties();
		}

		public void StopFile(string strFileHash)
		{
			if (apw)
			{
				CKernel.FilesList.StopFile(CKernel.StringToHash(strFileHash));
			}
		}

		public void CancelFile(string strFileHash)
		{
			if (apw)
			{
				CKernel.FilesList.CancelFile(strFileHash);
			}
		}

		public void ResumeFile(string strFileHash)
		{
			if (apw)
			{
				CKernel.FilesList.ResumeFile(strFileHash);
			}
		}

		public void SetFileUploadPrioriry(string strFileHash, Constants.Priority priority)
		{
			if (apw)
			{
				CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
				if (cElement != null)
				{
					cElement.File.UpPriority = priority;
				}
			}
		}

		public void SetFileDownloadPrioriry(string strFileHash, Constants.Priority priority)
		{
			if (apw)
			{
				CKernel.FilesList.SetDownloadPriority(strFileHash, priority);
			}
		}

		public void SetFileName(string strFileHash, string newName)
		{
			if (apw)
			{
				CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
				if (cElement != null)
				{
					cElement.File.FileName = newName;
				}
			}
		}

		public void SetFileComment(string strFileHash, string strComment, byte rating)
		{
			if (apw)
			{
				CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
				if (cElement != null)
				{
					cElement.File.Comment = strComment;
					cElement.File.Rating = rating;
				}
			}
		}

		public void GetFileComment(string strFileHash, ref string strComment, ref byte rating)
		{
			if (apw)
			{
				CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
				if (cElement != null)
				{
					strComment = cElement.File.Comment;
					rating = cElement.File.Rating;
				}
			}
		}

		public void RefreshSharedList()
		{
			if (apw)
			{
				CKernel.FilesList.RefreshSharedList();
			}
		}

		public int GetConnectionsNumber()
		{
			if (apw)
			{
				return CKernel.ConnectionsList.Count();
			}
			return 0;
		}

		public InterfaceCategory[] GetCategories()
		{
			if (apw)
			{
				lock (CKernel.CategoriesList.List.SyncRoot)
				{
					InterfaceCategory[] array = new InterfaceCategory[CKernel.CategoriesList.List.Count];
					for (int i = 0; i < CKernel.CategoriesList.List.Count; i++)
					{
						array[i] = CCategoryToInterfaceCategory((CCategory)CKernel.CategoriesList.List[i]);
					}
					return array;
				}
			}
			return null;
		}

		public bool AddorUpdateCategory(uint ID, string name, string auto, uint color, string folder)
		{
			if (apw)
			{
				bool result = CKernel.CategoriesList.AddorUpdateCategory(ID, name, auto, color, folder);
				CKernel.FilesList.CheckAllFilesForAllCategories();
				return result;
			}
			return false;
		}

		public void SetFileCategory(string strFileHash, string category)
		{
			if (apw)
			{
				CKernel.FilesList.SetFileCategory(strFileHash, category);
			}
		}

		public void SetFileMaxSources(string strFileHash, uint maxSources)
		{
			if (apw)
			{
				CElement cElement = CKernel.FilesList[CKernel.StringToHash(strFileHash)];
				if (cElement != null)
				{
					cElement.File.MaxSources = maxSources;
				}
			}
		}

		public InterfaceCategory GetCategoryByName(string name)
		{
			if (apw)
			{
				return CCategoryToInterfaceCategory(CKernel.CategoriesList.GetCategoryByName(name));
			}
			return null;
		}

		public bool RemoveCategory(uint ID)
		{
			if (apw)
			{
				CKernel.FilesList.UnMarkFilesWithCategory(ID);
				return CKernel.CategoriesList.RemoveCategory(ID);
			}
			return false;
		}

		public InterfaceCategory CCategoryToInterfaceCategory(CCategory category)
		{
			if (category == null)
			{
				return null;
			}
			InterfaceCategory interfaceCategory = new InterfaceCategory();
			interfaceCategory.ID = category.ID;
			interfaceCategory.Name = category.Name;
			interfaceCategory.Color = category.Color;
			interfaceCategory.AutoString = category.AutoString;
			interfaceCategory.Folder = category.Folder;
			return interfaceCategory;
		}

		public DateTime GetKernelStartedTime()
		{
			return CKernel.GlobalStatistics.KernelStartedTime;
		}

		public string GetLocalIP()
		{
			try
			{
				IPHostEntry hostByName = Dns.GetHostByName(Dns.GetHostName());
				return hostByName.AddressList[0].ToString();
			}
			catch
			{
				return "";
			}
		}

		public string GetPublicIP()
		{
			try
			{
				uint uInt = CKernel.Preferences.GetUInt("ID");
				if (uInt < 16777216)
				{
					return "";
				}
				IPAddress iPAddress = new IPAddress(uInt);
				return iPAddress.ToString();
			}
			catch
			{
				return "";
			}
		}

		public void InitializeLocalTelnetSession(Stream out_st, Stream in_st)
		{
			CKernel.LocalTelnetSession = new CTelnetSession(this, out_st, in_st, in_IsLocal: true);
		}
	}
	public class CIPFilter
	{
		private struct IPRange
		{
			private uint m_IPfrom;

			private uint m_IPto;

			private byte m_Filter;

			private string m_Description;

			public uint IPfrom => m_IPfrom;

			public uint IPto => m_IPto;

			public byte Filter => m_Filter;

			public string Description => m_Description;

			public IPRange(uint IPfrom, uint IPto, byte Filter, string Description)
			{
				m_IPfrom = IPfrom;
				m_IPto = IPto;
				m_Filter = Filter;
				m_Description = Description;
			}
		}

		private class IPRangeSorter : IComparer
		{
			public int Compare(object x, object y)
			{
				if (x == null || y == null)
				{
					return 0;
				}
				IPRange iPRange = (IPRange)x;
				IPRange iPRange2 = (IPRange)y;
				if (iPRange.IPfrom < iPRange2.IPfrom)
				{
					return -1;
				}
				return 1;
			}
		}

		private ArrayList m_IPFilterList = new ArrayList();

		private string m_BlockedIPDescription;

		private bool m_IsFilterDatExists;

		private byte m_maxFilter;

		private DateTime m_LastDisplayTotal;

		private uint m_TotalHits;

		public string BlockedIPDescription => m_BlockedIPDescription;

		public bool IsFilterDatExists => m_IsFilterDatExists;

		public CIPFilter()
		{
			m_LastDisplayTotal = DateTime.Now;
		}

		public bool LoadIPFilter(string path, string fileName, byte maxFilter)
		{
			int num = 0;
			m_maxFilter = maxFilter;
			string text = Path.Combine(path, fileName);
			if (File.Exists(text + ".zip"))
			{
				try
				{
					ZipInputStream zipInputStream = new ZipInputStream(File.OpenRead(text + ".zip"));
					string text2 = "";
					ZipEntry nextEntry;
					while ((nextEntry = zipInputStream.GetNextEntry()) != null)
					{
						text2 = Path.GetFileName(nextEntry.Name);
						if (!(text2 != string.Empty))
						{
							continue;
						}
						FileStream fileStream = File.Create(text2 + ".unzip");
						int num2 = 2048;
						byte[] array = new byte[2048];
						while (true)
						{
							num2 = zipInputStream.Read(array, 0, array.Length);
							if (num2 <= 0)
							{
								break;
							}
							fileStream.Write(array, 0, num2);
						}
						fileStream.Close();
					}
					zipInputStream.Close();
					File.Copy(Path.Combine(path, text2 + ".unzip"), text + ".dat", overwrite: true);
					File.Delete(Path.Combine(path, text2 + ".unzip"));
					File.Delete(text + ".zip");
				}
				catch (Exception)
				{
				}
			}
			text += ".dat";
			if (File.Exists(text))
			{
				using (StreamReader streamReader = File.OpenText(text))
				{
					string text3 = "";
					while ((text3 = streamReader.ReadLine()) != null)
					{
						try
						{
							if (text3.Length >= 18 && text3[0] != '#' && text3[0] != '/')
							{
								string[] array2 = text3.Split('-', ',', ',');
								byte b = Convert.ToByte(array2[2]);
								if (b <= m_maxFilter)
								{
									uint iPfrom = IPConvert(array2[0]);
									uint iPto = IPConvert(array2[1]);
									IPRange iPRange = new IPRange(iPfrom, iPto, b, array2[3]);
									m_IPFilterList.Add(iPRange);
									num++;
								}
							}
						}
						catch (Exception)
						{
						}
					}
				}
				m_IPFilterList.Sort(new IPRangeSorter());
				CLog.Log(Constants.Log.Info, "IP_FILTER_LOADED", num.ToString(), fileName);
				m_IsFilterDatExists = true;
				return m_IsFilterDatExists;
			}
			m_IsFilterDatExists = false;
			return m_IsFilterDatExists;
		}

		public bool BlockIP(uint in_IPtoTest)
		{
			return BlockIP(in_IPtoTest, m_maxFilter);
		}

		public bool BlockIP(uint in_IPtoTest, byte in_filter)
		{
			try
			{
				byte filter = in_filter;
				uint iPtoTest = IPConvert(in_IPtoTest);
				return IsFiltered(iPtoTest, filter);
			}
			catch (Exception)
			{
				return false;
			}
		}

		public bool BlockIP(string in_IPtoTest)
		{
			return BlockIP(in_IPtoTest, m_maxFilter);
		}

		public bool BlockIP(string in_IPtoTest, byte in_filter)
		{
			try
			{
				byte filter = in_filter;
				uint iPtoTest = IPConvert(in_IPtoTest);
				return IsFiltered(iPtoTest, filter);
			}
			catch (Exception)
			{
				return false;
			}
		}

		private bool IsFiltered(uint IPtoTest, byte filter)
		{
			if (m_IPFilterList.Count == 0 || IPtoTest == 0)
			{
				return false;
			}
			if (DateTime.Now - m_LastDisplayTotal > new TimeSpan(0, 20, 0))
			{
				m_LastDisplayTotal = DateTime.Now;
				CLog.Log(Constants.Log.Notify, "TOTAL_IP_BLOCKED", m_TotalHits.ToString());
			}
			foreach (object iPFilter in m_IPFilterList)
			{
				IPRange iPRange = (IPRange)iPFilter;
				if (iPRange.IPfrom > IPtoTest)
				{
					return false;
				}
				if (IPtoTest <= iPRange.IPto && IPtoTest >= iPRange.IPfrom && iPRange.Filter < filter)
				{
					m_BlockedIPDescription = iPRange.Description;
					m_TotalHits++;
					return true;
				}
			}
			return false;
		}

		private uint IPConvert(uint in_IP)
		{
			string in_IP2 = new IPAddress(in_IP).ToString();
			return IPConvert(in_IP2);
		}

		private uint IPConvert(string in_IP)
		{
			string[] array = in_IP.Split(".".ToCharArray());
			try
			{
				return Convert.ToUInt32(array[0]) * 16777216 + Convert.ToUInt32(array[1]) * 65536 + Convert.ToUInt32(array[2]) * 256 + Convert.ToUInt32(array[3]);
			}
			catch (Exception ex)
			{
				throw ex;
			}
		}
	}
	public class CKernel
	{
		public const string CONFIG_FILE = "config.xml";

		internal static Config Preferences;

		internal static Globalization Globalization;

		internal static CListener Listener;

		internal static CConnectionsList ConnectionsList;

		internal static CServersList ServersList;

		internal static CFilesList FilesList;

		internal static CClientsList ClientsList;

		internal static CFriendsList FriendsList;

		public static CInterfaceGateway[] InterfaceGateway = new CInterfaceGateway[5];

		internal static CQueue Queue;

		internal static SortedList Searchs;

		internal static int LastSearch;

		internal static CUDPListener UDPListener;

		internal static CRemoting Sremoto;

		internal static CStatistics GlobalStatistics;

		internal static ChttpDownload httpDownload;

		internal static CIPFilter IPFilter;

		internal static CSourcesOld SourcesOld;

		internal static CWebCache WebCache;

		internal static CWebServer WebServer;

		internal static CTelnetSession LocalTelnetSession;

		internal static CTelnetListener TelnetListener;

		internal static CCategoriesList CategoriesList;

		private static bool m_PortChanged;

		private static string m_Version;

		internal static string LastLogMessage;

		public static string Version => m_Version;

		public static string DllDirectory
		{
			get
			{
				string location = Assembly.GetExecutingAssembly().Location;
				return Path.GetDirectoryName(location) + Path.DirectorySeparatorChar;
			}
		}

		public static string LangDirectory
		{
			get
			{
				string dllDirectory = DllDirectory;
				return dllDirectory + "Language" + Path.DirectorySeparatorChar;
			}
		}

		public CKernel()
		{
			m_PortChanged = false;
			LastLogMessage = "";
			m_Version = 1u + "." + 8u.ToString("00");
			Preferences = new Config(DllDirectory, "config.xml", "0.02", "lphantKernel");
			Preferences.PropertyChanged += OnPropertyChanged;
			Preferences.PropertyDefaults += OnGetDefaultProperty;
			Preferences.PropertyLoaded += OnPropertyLoaded;
			Preferences.LoadProperties();
			Globalization = new Globalization(LangDirectory, "kernel_", "xml", Preferences.GetString("Language"));
			SourcesOld = new CSourcesOld();
			Listener = new CListener();
			ConnectionsList = new CConnectionsList();
			ServersList = new CServersList();
			FilesList = new CFilesList();
			ClientsList = new CClientsList();
			WebCache = new CWebCache();
			WebCache.StartWebCache();
			InterfaceGateway[0] = new CInterfaceGateway();
			InterfaceGateway[0].apw = true;
			FriendsList = new CFriendsList();
			GlobalStatistics = new CStatistics();
			if (Preferences.GetBool("RemoteControlEnabled"))
			{
				Sremoto = new CRemoting();
			}
			Searchs = new SortedList();
			Queue = new CQueue();
			UDPListener = new CUDPListener();
			CategoriesList = new CCategoriesList();
			WebServer = new CWebServer();
			if (Preferences.GetBool("TelnetInterfaceEnabled"))
			{
				TelnetListener = new CTelnetListener(Preferences.GetUShort("TelnetInterfacePort"));
			}
			httpDownload = new ChttpDownload();
			httpDownload.Downloaded += OnFileDownloaded;
		}

		internal static void StartKernel()
		{
			FilesList.LoadSharedFiles();
			UDPListener.Start();
			Listener.Start();
			if (TelnetListener != null)
			{
				TelnetListener.Start();
			}
			CLog.Log(Constants.Log.Notify, "INIT_KRN", Version);
			LastSearch = 1;
			if (Preferences.GetBool("IPFilterEnabled"))
			{
				IPFilter = new CIPFilter();
				IPFilter.LoadIPFilter(DllDirectory, "ipfilter", 128);
			}
			else
			{
				IPFilter = null;
			}
			if (Preferences.GetBool("DownloadServerMet"))
			{
				httpDownload.DownloadFile(Preferences.GetString("ServerMetUri"), "", "server.met", IsThreaded: false);
			}
			else
			{
				ServersList.Load("", clear: true);
			}
			string[] infoToLog = new string[3] { "version", "log", "statusbar" };
			httpDownload.GetInfoXML("http://www.lphant.com/Messages/vcheck.php?version=" + 108u + "&language=" + Globalization.Language, infoToLog, IsThreaded: true);
			if (Preferences.GetBool("AutoReconnect"))
			{
				ServersList.ConnectToAnyServer();
			}
		}

		~CKernel()
		{
			Preferences.PropertyChanged -= OnPropertyChanged;
			Preferences.PropertyDefaults -= OnGetDefaultProperty;
			Preferences.PropertyLoaded -= OnPropertyLoaded;
			httpDownload.Downloaded -= OnFileDownloaded;
		}

		public void DoReportBug(string exception)
		{
			try
			{
				string address = "http://www.lphant.com/report/bugs.php";
				WebClient webClient = new WebClient();
				NameValueCollection nameValueCollection = new NameValueCollection();
				nameValueCollection.Add("version", 8u.ToString());
				nameValueCollection.Add("exception", exception);
				nameValueCollection.Add("username", Preferences.GetString("UserName", ""));
				byte[] bytes = webClient.UploadValues(address, "POST", nameValueCollection);
				string text = Encoding.ASCII.GetString(bytes);
				_ = text == "100";
			}
			catch
			{
			}
		}

		internal void OnFileDownloaded(object sender, EventArgs e)
		{
			ServersList.Load("", clear: false);
		}

		internal void OnGetDefaultProperty(object sender, PropertyDefaultArgs e)
		{
			switch (e.Key)
			{
			case "TCPPort":
				e.Value = (ushort)4662;
				break;
			case "UDPPort":
				e.Value = (ushort)4672;
				break;
			case "UseEmuleProtocol":
				e.Value = true;
				break;
			case "MaxServerFails":
				e.Value = (short)2;
				break;
			case "UserName":
				e.Value = "http://www.lphant.com";
				break;
			case "AutoReconnect":
				e.Value = false;
				break;
			case "ICHEnabled":
				e.Value = true;
				break;
			case "MaxUploadRate":
				e.Value = 10f;
				break;
			case "AutoExtendSearch":
				e.Value = true;
				break;
			case "ID":
				e.Value = 0u;
				break;
			case "MaxDownloadRate":
				e.Value = 55f;
				break;
			case "MaxConnections":
				e.Value = 140;
				break;
			case "QueueLength":
				e.Value = 200;
				break;
			case "MaxSourcesPerFile":
				e.Value = 900;
				break;
			case "RemoteControlEnabled":
				e.Value = false;
				break;
			case "DownloadServerMet":
				e.Value = false;
				break;
			case "ServerMetUri":
				e.Value = "http://www.esel-paradies.de/server/best/server.met";
				break;
			case "AllowViewShared":
				e.Value = Constants.AllowViewShared.Nobody;
				break;
			case "UserHash":
			{
				byte[] array4 = new byte[16];
				Random random3 = new Random();
				random3.NextBytes(array4);
				if (Preferences.GetBool("UseEmuleProtocol", defaultvalue: true))
				{
					array4[5] = 14;
					array4[14] = 111;
				}
				e.Value = array4;
				break;
			}
			case "SharedFolders":
			{
				string[] array3 = new string[1];
				Directory.CreateDirectory(DllDirectory + "incoming");
				array3[0] = DllDirectory + "incoming";
				e.Value = array3;
				break;
			}
			case "TempFolders":
			{
				string[] array2 = new string[1];
				Directory.CreateDirectory(DllDirectory + "temp");
				array2[0] = DllDirectory + "temp";
				e.Value = array2;
				break;
			}
			case "RemoteControlPort":
			{
				Random random2 = new Random();
				e.Value = random2.Next(6000, 8000);
				break;
			}
			case "RemotePassword":
			{
				Random random = new Random();
				byte[] array = new byte[10];
				random.NextBytes(array);
				e.Value = HashToString(array);
				break;
			}
			case "Language":
				e.Value = CultureInfo.CurrentCulture.Name;
				break;
			case "OSigEnabled":
				e.Value = false;
				break;
			case "UpdateServerListFromClient":
				e.Value = false;
				break;
			case "UpdateServerListFromServer":
				e.Value = true;
				break;
			case "IPFilterEnabled":
				e.Value = false;
				break;
			case "ReceiveMessageFromFriendOnly":
				e.Value = false;
				break;
			case "CompressionMethod":
				e.Value = "Zip";
				break;
			case "StartNextStoppedFile":
				e.Value = false;
				break;
			case "WebCacheEnabled":
				e.Value = false;
				break;
			case "WebCacheProxy":
				e.Value = "";
				break;
			case "WebCacheProxyPort":
				e.Value = (ushort)3128;
				break;
			case "WebInterfaceEnabled":
				e.Value = false;
				break;
			case "TelnetInterfaceEnabled":
				e.Value = false;
				break;
			case "TelnetInterfacePort":
				e.Value = (ushort)2003;
				break;
			}
		}

		internal void OnPropertyChanged(object sender, PropertyEventArgs e)
		{
			if (e.Key == "MaxDownloadRate")
			{
				float num = Preferences.GetFloat("MaxUploadRate");
				float num2 = (float)e.NewValue;
				if (num2 < 1f)
				{
					e.NewValue = 1f;
				}
				if (num * 4f < num2 && num < 9f)
				{
					e.NewValue = num * 4f;
				}
			}
			if (e.Key == "MaxUploadRate")
			{
				float num3 = (float)e.NewValue;
				float num4 = Preferences.GetFloat("MaxDownloadRate");
				if (num3 < 1f)
				{
					e.NewValue = 1f;
				}
				if (num3 * 4f < num4 && num3 < 9f)
				{
					Preferences.SetProperty("MaxDownloadRate", num3 * 4f, raise: false);
				}
			}
			if (e.Key == "RemotePassword")
			{
				MD5 mD = MD5.Create();
				byte[] array = null;
				string text = (string)e.NewValue;
				array = new byte[text.Length];
				for (int i = 0; i < text.Length; i++)
				{
					array[i] = Convert.ToByte(text[i]);
				}
				byte[] hash = mD.ComputeHash(array);
				e.NewValue = HashToString(hash);
			}
			if (e.Key == "Language")
			{
				Globalization.Language = e.NewValue.ToString();
			}
			if (e.Key == "IPFilterEnabled")
			{
				if ((bool)e.NewValue)
				{
					IPFilter = new CIPFilter();
					IPFilter.LoadIPFilter(DllDirectory, "ipfilter", 128);
				}
				else
				{
					IPFilter = null;
				}
			}
			if (e.Key == "TCPPort")
			{
				m_PortChanged = true;
				if (e.NewValue != e.OldValue)
				{
					Listener.Stop();
					Listener = new CListener((ushort)e.NewValue);
					Listener.Start();
					ServersList.ConnectToAnyServer();
					ServersList.ConnectToAnyServer();
				}
			}
			if (e.Key == "UDPPort" && e.NewValue != e.OldValue)
			{
				UDPListener.Close();
				UDPListener = new CUDPListener();
				UDPListener.Start();
			}
			if (e.Key == "TempFolders")
			{
				ArrayList arrayList = new ArrayList((Array)e.NewValue);
				ArrayList arrayList2 = new ArrayList((Array)e.OldValue);
				foreach (string item in (Array)e.OldValue)
				{
					if (!arrayList.Contains(item))
					{
						FilesList.RemoveIncompleteFolder(item);
					}
				}
				foreach (string item2 in (Array)e.NewValue)
				{
					if (!arrayList2.Contains(item2))
					{
						FilesList.AddNewIncompleteFolder(item2);
					}
				}
			}
			if (e.Key == "SharedFolders")
			{
				string text4 = "";
				string text5 = "";
				foreach (string item3 in (Array)e.OldValue)
				{
					text4 += item3;
				}
				foreach (string item4 in (Array)e.NewValue)
				{
					text5 += item4;
				}
				if (text4 != text5)
				{
					FilesList.RefreshSharedList();
				}
			}
			if (e.Key == "WebCacheEnabled" || e.Key == "WebCacheProxy" || e.Key == "WebCacheProxyPort")
			{
				WebCache.ReStartWebCache();
			}
			if (e.Key == "TelnetInterfaceEnabled")
			{
				if (!(bool)e.NewValue)
				{
					if (TelnetListener != null)
					{
						TelnetListener.Stop();
					}
					TelnetListener = null;
				}
				else if ((bool)e.OldValue != (bool)e.NewValue)
				{
					if (TelnetListener != null)
					{
						TelnetListener.Stop();
					}
					TelnetListener = new CTelnetListener(Preferences.GetUShort("TelnetInterfacePort"));
					TelnetListener.Start();
				}
			}
			if (e.Key == "TelnetInterfacePort")
			{
				if (TelnetListener != null)
				{
					TelnetListener.Stop();
				}
				TelnetListener = new CTelnetListener((ushort)e.NewValue);
				TelnetListener.Start();
			}
		}

		internal void OnPropertyLoaded(object sender, PropertyLoadedArgs e)
		{
			float num = Preferences.GetFloat("MaxUploadRate");
			float num2 = Preferences.GetFloat("MaxDownloadRate");
			if (num * 4f < num2 && num < 9f)
			{
				Preferences.SetProperty("MaxDownloadRate", num * 4f, raise: false);
			}
		}

		internal static void CloseKernel()
		{
			CategoriesList.Save();
			if (m_PortChanged)
			{
				Preferences.SetProperty("ID", 0);
			}
			Preferences.SaveProperties();
			Listener.Stop();
			if (TelnetListener != null)
			{
				TelnetListener.Stop();
			}
			ConnectionsList.CloseAll();
			WebCache.EndWebCache();
			Preferences.SetProperty("AutoReconnect", false);
			ServersList.Save("");
			FilesList.CloseDownloads("", stop: true);
			FilesList.SaveList("");
			Queue.Clean(stop: true);
			if (ServersList.ActiveServer != null)
			{
				ServersList.ActiveServer.Disconnect();
			}
			FilesList.CancelFilesHashing();
		}

		internal bool StartServer()
		{
			return Listener.Start();
		}

		internal void StopServer()
		{
			Listener.Stop();
		}

		internal int ConnectedClientsNumber()
		{
			return ConnectionsList.Count();
		}

		internal static string HashToString(byte[] Hash)
		{
			string text = BitConverter.ToString(Hash);
			return text.Replace("-", "");
		}

		internal static byte[] StringToHash(string strHash)
		{
			byte[] array = new byte[16];
			for (int i = 0; i != 16; i++)
			{
				array[i] = byte.Parse(strHash.Substring(i * 2, 2), NumberStyles.HexNumber);
			}
			return array;
		}

		internal static bool SameHash(ref byte[] Hash1, ref byte[] Hash2)
		{
			if (Hash1 == null || Hash2 == null)
			{
				return false;
			}
			if (Hash1.Length != Hash2.Length)
			{
				return false;
			}
			if (Hash1[0] == Hash2[0] && Hash1[1] == Hash2[1] && Hash1[2] == Hash2[2] && Hash1[3] == Hash2[3] && Hash1[4] == Hash2[4] && Hash1[5] == Hash2[5] && Hash1[6] == Hash2[6] && Hash1[7] == Hash2[7] && Hash1[8] == Hash2[8] && Hash1[9] == Hash2[9] && Hash1[10] == Hash2[10] && Hash1[11] == Hash2[11] && Hash1[12] == Hash2[12] && Hash1[13] == Hash2[13] && Hash1[14] == Hash2[14])
			{
				return Hash1[15] == Hash2[15];
			}
			return false;
		}

		internal static bool SameCrumb(ref byte[] Hash1, ref byte[] Hash2)
		{
			if (Hash1 == null || Hash2 == null)
			{
				return false;
			}
			if (Hash1.Length != Hash2.Length)
			{
				return false;
			}
			if (Hash1[0] == Hash2[0] && Hash1[1] == Hash2[1] && Hash1[2] == Hash2[2] && Hash1[3] == Hash2[3] && Hash1[4] == Hash2[4] && Hash1[5] == Hash2[5] && Hash1[6] == Hash2[6])
			{
				return Hash1[7] == Hash2[7];
			}
			return false;
		}

		internal static CClient GetClient(ArrayList list, uint ID, ushort port, uint serverIP, byte[] ClientHash)
		{
			CClient result = null;
			lock (list.SyncRoot)
			{
				foreach (CClient item in list)
				{
					byte[] userHash = item.UserHash;
					if (ClientHash != null && userHash != null)
					{
						if (userHash[0] == ClientHash[0] && userHash[1] == ClientHash[1] && userHash[2] == ClientHash[2] && userHash[3] == ClientHash[3] && userHash[4] == ClientHash[4] && userHash[5] == ClientHash[5] && userHash[6] == ClientHash[6] && userHash[7] == ClientHash[7] && userHash[8] == ClientHash[8] && userHash[9] == ClientHash[9] && userHash[10] == ClientHash[10] && userHash[11] == ClientHash[11] && userHash[12] == ClientHash[12] && userHash[13] == ClientHash[13] && userHash[14] == ClientHash[14] && userHash[15] == ClientHash[15])
						{
							result = item;
							break;
						}
					}
					else if (ID > 16777216)
					{
						if (port > 0)
						{
							if (item.UserID == ID && item.Port == port)
							{
								result = item;
								break;
							}
						}
						else if (item.UserID == ID)
						{
							result = item;
							break;
						}
					}
					else if (item.UserID == ID && item.Port == port && item.ServerIP == serverIP)
					{
						result = item;
						break;
					}
				}
			}
			return result;
		}

		internal void ConnectToServer(string strIP, ushort port)
		{
			if (port != 0 && port < 65531)
			{
				CServer cServer = new CServer(strIP, port);
				cServer.Connect();
			}
		}

		internal void ConnectToNetwork()
		{
			ServersList.ConnectToAnyServer();
		}

		internal void SaveServerList()
		{
			ServersList.Save("");
		}

		internal void LoadSharedFiles()
		{
			FilesList.LoadSharedFiles();
		}

		internal static void NewSearch(int searchID, string searchString, bool matchAnyWords, string type, uint maxSize, uint minSize, uint avaibility, string exclude)
		{
			LastSearch = searchID;
			if (ServersList.ActiveServer == null)
			{
				SearchEnded(searchID);
				return;
			}
			CSearcher value = new CSearcher(searchString, matchAnyWords, type, maxSize, minSize, avaibility, exclude);
			Searchs.Add(searchID, value);
		}

		internal static void ExtendSearch(int searchID)
		{
			CSearcher cSearcher = (CSearcher)Searchs[searchID];
			for (int i = 0; i < 5; i++)
			{
				cSearcher?.ExtendSearch();
			}
			if (ServersList.ActiveServer != null)
			{
				ServersList.ActiveServer.QueryMoreResults();
			}
		}

		internal static void DeleteSearch(int searchID)
		{
			((CSearcher)Searchs[searchID])?.CancelSearch();
			Searchs.Remove(searchID);
		}

		internal static string GetSoftwarebyID(uint ID)
		{
			return ID switch
			{
				0u => "eMule", 
				5u => "eMule", 
				1u => "cDonkey", 
				2u => "lMule", 
				3u => "aMule", 
				20u => "lphant", 
				50u => "eDonkeyHybrid", 
				51u => "eDonkey", 
				10u => "mlDonkey", 
				4u => "Shareaza", 
				53u => "old eMule", 
				55u => "?????", 
				_ => "????:" + ID, 
			};
		}

		internal static void NewFile(CElement element)
		{
			InterfaceFile file = InterfaceGateway[0].FileToInterfaceFile(element);
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].NewFile(file);
				}
			}
		}

		internal static void NewSharedFile(CElement element)
		{
			InterfaceFile file = InterfaceGateway[0].FileToInterfaceFile(element);
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].NewSharedFile(file);
				}
			}
		}

		internal static void RemovedSharedFile(CElement element)
		{
			InterfaceFile file = InterfaceGateway[0].FileToInterfaceFile(element);
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].RemovedSharedFile(file);
				}
			}
		}

		internal static void NewLogMessage(Constants.Log importance, string strMsg)
		{
			if (importance == Constants.Log.Notify)
			{
				LastLogMessage = strMsg;
			}
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].NewLogMessage(importance, strMsg);
				}
			}
		}

		internal static void SearchFileModified(CFileFound file, int SearchIndex)
		{
			InterfaceSearchedFile interfaceSearchedFile = new InterfaceSearchedFile();
			interfaceSearchedFile = InterfaceGateway[0].FileFountToInterfaceFileFound(file);
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].SearchFileModified(interfaceSearchedFile, SearchIndex);
				}
			}
		}

		internal static void NewFileFound(CFileFound file, int SearchIndex)
		{
			InterfaceSearchedFile interfaceSearchedFile = new InterfaceSearchedFile();
			interfaceSearchedFile = InterfaceGateway[0].FileFountToInterfaceFileFound(file);
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].NewFileFound(interfaceSearchedFile, SearchIndex);
				}
			}
		}

		internal static void SearchEnded(int searchID)
		{
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].SearchEnded(searchID);
				}
			}
		}

		internal static void NewUpload(CClient client)
		{
			InterfaceClient client2 = InterfaceGateway[0].ClientToInterfaceClient(client);
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].NewUpload(client2);
				}
			}
		}

		internal static void NewSource(CClient client, string strDownFileHash)
		{
			InterfaceClient client2 = InterfaceGateway[0].ClientToInterfaceClient(client);
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].NewSource(client2, strDownFileHash);
				}
			}
		}

		internal static void NewServer(CServer server)
		{
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].SubmitOnNewServer(server);
				}
			}
		}

		internal static void DeleteServer(uint ip, ushort port)
		{
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].SubmitOnDeleteServer(ip, port);
				}
			}
		}

		internal static void NewSearchTab(int searchID, string tabName)
		{
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].SubmitOnNewSearchTab(searchID, tabName);
				}
			}
		}

		internal static void NewSearchProgress(int progressPerCent, int searchID)
		{
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].SubmitOnNewSearchProgress(progressPerCent, searchID);
				}
			}
		}

		internal static void NewChatMessage(CClient client, string message)
		{
			for (int i = 0; i <= InterfaceGateway.Length - 1; i++)
			{
				if (InterfaceGateway[i] != null)
				{
					InterfaceGateway[i].SubmitOnNewChatMessage(client, message);
				}
			}
		}

		internal static void OSig(string filefullpath)
		{
			if (Preferences.GetBool("OSigEnabled"))
			{
				if (filefullpath.Length == 0)
				{
					filefullpath = DllDirectory + "onlinesig.dat";
				}
				FileStream stream;
				try
				{
					stream = File.Open(filefullpath, FileMode.Create, FileAccess.Write, FileShare.None);
				}
				catch
				{
					return;
				}
				StreamWriter streamWriter = new StreamWriter(stream);
				if (ServersList.ActiveServer != null)
				{
					streamWriter.Write("1|");
					streamWriter.Write(ServersList.ActiveServer.Name);
					streamWriter.Write("|");
					streamWriter.Write(ServersList.ActiveServer.IP);
					streamWriter.Write("|");
					streamWriter.Write(ServersList.ActiveServer.Port);
					streamWriter.Write("|");
				}
				else
				{
					streamWriter.Write(0);
				}
				streamWriter.Write("\n");
				streamWriter.Write(FilesList.GlobalDownSpeed);
				streamWriter.Write("|");
				streamWriter.Write(Queue.GetUploadSpeed());
				streamWriter.Write("|");
				streamWriter.Write(Queue.Count);
				streamWriter.Close();
			}
		}
	}
	public class CLinks
	{
		private bool m_isFileLink;

		private bool m_isServerLink;

		private string m_filename;

		private string m_filesize;

		private string m_filehash;

		private string m_serverIP;

		private string m_serverPort;

		private stDatosFuente[] m_clients;

		private bool m_ErrorFound;

		public bool IsFileLink
		{
			get
			{
				if (m_isFileLink)
				{
					return !m_ErrorFound;
				}
				return false;
			}
		}

		public bool IsServerLink
		{
			get
			{
				if (m_isServerLink)
				{
					return !m_ErrorFound;
				}
				return false;
			}
		}

		public string FileName => m_filename;

		public uint FileSize => Convert.ToUInt32(m_filesize);

		public byte[] FileHash => CKernel.StringToHash(m_filehash);

		public string ServerIP => m_serverIP;

		public ushort ServerPort => Convert.ToUInt16(m_serverPort);

		public stDatosFuente[] Clients => m_clients;

		public CLinks()
		{
		}

		public CLinks(string elink)
		{
			Parse(elink);
		}

		public bool Parse(string elink)
		{
			m_ErrorFound = false;
			elink = m_ExtractType(elink);
			if (m_ErrorFound)
			{
				return m_ErrorFound;
			}
			if (m_isFileLink)
			{
				elink = m_ExtractFileInfo(elink);
				if (elink.Length > 1 && !m_ErrorFound)
				{
					elink = m_ExtractSourcesInfo(elink);
				}
			}
			else
			{
				m_ErrorFound = m_ExtractServersInfo(elink);
			}
			return m_ErrorFound;
		}

		private bool m_ExtractServersInfo(string elink)
		{
			Regex regex = new Regex("(?<serverIP>[0-9.]+\\.[0-9.]+\\.[0-9.]+\\.[0-9.]+)\\|(?<serverPort>[0-9]+)\\|(?<rest>.*)", RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
			Match match = regex.Match(elink);
			if (match.Success)
			{
				m_serverIP = match.Result("${serverIP}");
				m_serverPort = match.Result("${serverPort}");
				if (uint.Parse(m_serverPort) > 65535)
				{
					m_ErrorFound = true;
					return true;
				}
				return false;
			}
			m_ErrorFound = true;
			return true;
		}

		private string m_ExtractSourcesInfo(string elink)
		{
			Regex regex = new Regex("\\/\\|sources(?<sources>.*)\\|(?<rest>.*)", RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
			Match match = regex.Match(elink);
			if (match.Success)
			{
				string text = match.Result("${sources}");
				ArrayList arrayList = new ArrayList();
				while (text.Length > 0)
				{
					regex = new Regex(",(?<ip>[0-9.]+\\.[0-9.]+\\.[0-9.]+\\.[0-9.]+):(?<port>[0-9]+)(?<sources>.*)", RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
					match = regex.Match(text);
					if (!match.Success)
					{
						break;
					}
					stDatosFuente stDatosFuente2 = default(stDatosFuente);
					IPAddress iPAddress = IPAddress.Parse(match.Result("${ip}"));
					stDatosFuente2.IP = BitConverter.ToUInt32(iPAddress.GetAddressBytes(), 0);
					stDatosFuente2.Port = Convert.ToUInt16(match.Result("${port}"));
					arrayList.Add(stDatosFuente2);
					text = match.Result("${sources}");
				}
				if (arrayList.Count > 0)
				{
					m_clients = new stDatosFuente[arrayList.Count];
					int num = 0;
					foreach (object item in arrayList)
					{
						stDatosFuente stDatosFuente3 = (stDatosFuente)item;
						m_clients[num] = stDatosFuente3;
						num++;
					}
				}
				return text;
			}
			return "";
		}

		private string m_ExtractFileInfo(string elink)
		{
			Regex regex = new Regex("(?<name>.+)\\|(?<size>\\d+)\\|(?<hash>[0-9a-fA-F]{32})\\|(?<rest>.*)", RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
			Match match = regex.Match(elink);
			if (match.Success)
			{
				m_filename = match.Result("${name}");
				m_filesize = match.Result("${size}");
				m_filehash = match.Result("${hash}");
				if (m_filesize == "0")
				{
					m_ErrorFound = true;
					return "";
				}
				return match.Result("${rest}");
			}
			m_ErrorFound = true;
			return "";
		}

		private string m_ExtractType(string elink)
		{
			if (elink == null)
			{
				m_ErrorFound = true;
				return "";
			}
			Regex regex = new Regex("ed2k:\\/\\/\\|(?<class>file|server)\\|(?<rest>.*)", RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
			Match match = regex.Match(elink);
			if (match.Success)
			{
				m_isServerLink = match.Result("${class}") == "server";
				m_isFileLink = !m_isServerLink;
				return match.Result("${rest}");
			}
			m_ErrorFound = true;
			return "";
		}
	}
	internal class CListener : TcpListener
	{
		private Thread m_ServerThread;

		public new bool Start()
		{
			bool result;
			try
			{
				m_ServerThread = new Thread(m_ListenerProc);
				m_ServerThread.Name = "TCP listener";
				base.Start();
				result = true;
				m_ServerThread.Start();
			}
			catch
			{
				result = false;
				CLog.Log(Constants.Log.Verbose, "PORT_INUSE", CKernel.Preferences.GetUShort("TCPPort"));
			}
			return result;
		}

		public new void Stop()
		{
			try
			{
				base.Stop();
				if (m_ServerThread != null && m_ServerThread.IsAlive)
				{
					m_ServerThread.Abort();
				}
			}
			catch
			{
			}
		}

		public CListener(ushort port)
			: base(IPAddress.Any, port)
		{
		}

		public CListener()
			: base(IPAddress.Any, CKernel.Preferences.GetUShort("TCPPort"))
		{
			base.Server.SetSocketOption(SocketOptionLevel.Socket, SocketOptionName.ReuseAddress, 1);
		}

		private void m_ListenerProc()
		{
			Thread.Sleep(1000);
			while (m_ServerThread.IsAlive && base.Active)
			{
				Socket socket = null;
				try
				{
					socket = AcceptSocket();
					socket.Blocking = false;
				}
				catch
				{
				}
				if (socket != null)
				{
					if (CKernel.IPFilter == null || !CKernel.IPFilter.BlockIP(BitConverter.ToUInt32(((IPEndPoint)socket.RemoteEndPoint).Address.GetAddressBytes(), 0)))
					{
						new CConnection(socket);
						continue;
					}
					CLog.Log(Constants.Log.Verbose, "IP_BLOCKED", ((IPEndPoint)socket.RemoteEndPoint).Address.ToString(), CKernel.IPFilter.BlockedIPDescription);
					socket.Shutdown(SocketShutdown.Both);
					socket.Close();
				}
			}
		}

		~CListener()
		{
			base.Stop();
			try
			{
				if (m_ServerThread != null && m_ServerThread.IsAlive)
				{
					m_ServerThread.Abort();
				}
			}
			catch
			{
			}
		}
	}
	public class CUDPListener
	{
		private Socket m_UDPListenerSocket;

		private byte[] m_UDPSendPacket;

		private byte[] m_UDPReceivePacket;

		private IPEndPoint m_RemoteIPEndPoint;

		private EndPoint m_RemoteEndPoint;

		private bool m_PortIsAccesible;

		public bool PortIsAccesible => m_PortIsAccesible;

		public void Start()
		{
			try
			{
				m_PortIsAccesible = false;
				m_UDPSendPacket = new byte[5000];
				m_UDPReceivePacket = new byte[5000];
				m_UDPListenerSocket = new Socket(AddressFamily.InterNetwork, SocketType.Dgram, ProtocolType.Udp);
				IPEndPoint localEP = new IPEndPoint(IPAddress.Any, CKernel.Preferences.GetUShort("UDPPort"));
				m_UDPListenerSocket.Bind(localEP);
				m_ReceivePacket();
			}
			catch
			{
				CLog.Log(Constants.Log.Verbose, "PORT_INUSE", CKernel.Preferences.GetUShort("UDPPort"));
			}
		}

		public void Close()
		{
			m_UDPListenerSocket.Shutdown(SocketShutdown.Both);
			m_UDPListenerSocket.Close();
			m_UDPListenerSocket = null;
		}

		private void m_ReceivePacket()
		{
			m_RemoteIPEndPoint = new IPEndPoint(IPAddress.Any, 0);
			m_RemoteEndPoint = m_RemoteIPEndPoint;
			try
			{
				m_UDPListenerSocket.BeginReceiveFrom(m_UDPReceivePacket, 0, 5000, SocketFlags.None, ref m_RemoteEndPoint, m_OnUDPPacketReceived, null);
			}
			catch (Exception)
			{
				if (m_UDPReceivePacket == null)
				{
					m_UDPReceivePacket = new byte[5000];
				}
				if (m_UDPListenerSocket != null)
				{
					m_ReceivePacket();
				}
			}
		}

		private void m_OnUDPPacketReceived(IAsyncResult ar)
		{
			int num = 0;
			try
			{
				num = m_UDPListenerSocket.EndReceiveFrom(ar, ref m_RemoteEndPoint);
			}
			catch
			{
			}
			if (num > 0)
			{
				switch ((Protocol.ProtocolType)m_UDPReceivePacket[0])
				{
				case Protocol.ProtocolType.eMule:
				{
					byte command3 = m_UDPReceivePacket[1];
					MemoryStream packet3 = new MemoryStream(m_UDPReceivePacket, 2, num - 2);
					m_ProcessUDPPacket(command3, ref packet3);
					break;
				}
				case Protocol.ProtocolType.eDonkey:
				{
					byte command2 = m_UDPReceivePacket[1];
					MemoryStream packet2 = new MemoryStream(m_UDPReceivePacket, 2, num - 2);
					m_ProcessServerUDPPacket(command2, ref packet2);
					break;
				}
				case Protocol.ProtocolType.WebCache:
				{
					byte command = m_UDPReceivePacket[1];
					MemoryStream packet = new MemoryStream(m_UDPReceivePacket, 2, num - 2);
					m_ProcessWebCacheUDPPacket(command, ref packet);
					break;
				}
				}
			}
			m_ReceivePacket();
		}

		private void m_ProcessUDPPacket(byte command, ref MemoryStream packet)
		{
			try
			{
				switch ((Protocol.ClientCommandExtUDP)command)
				{
				case Protocol.ClientCommandExtUDP.ReaskFilePing:
				{
					if (!m_PortIsAccesible)
					{
						CLog.Log(Constants.Log.Info, "UDP_PORT_IS_OPEN");
					}
					m_PortIsAccesible = true;
					CFileReaskUDP cFileReaskUDP = new CFileReaskUDP(packet);
					byte[] fileHash = cFileReaskUDP.FileHash;
					CElement cElement = CKernel.FilesList[fileHash];
					MemoryStream memoryStream;
					if (cElement == null)
					{
						memoryStream = new MemoryStream(2);
						new CFileNotFoundUDP(memoryStream);
					}
					else
					{
						m_RemoteIPEndPoint = (IPEndPoint)m_RemoteEndPoint;
						CClient foundClient = null;
						ushort num = CKernel.Queue.RefreshClientUDP(BitConverter.ToUInt32(m_RemoteIPEndPoint.Address.GetAddressBytes(), 0), (ushort)m_RemoteIPEndPoint.Port, ref foundClient);
						if (num <= 0)
						{
							memoryStream = new MemoryStream(2);
							new CQueueFullUDP(memoryStream);
						}
						else
						{
							memoryStream = new MemoryStream(4);
							new CQueuePositionUDP(memoryStream, num, cElement.File.ChunksStatus, foundClient.VersionUDP);
						}
					}
					SendPacketUDP(memoryStream.GetBuffer(), m_RemoteIPEndPoint);
					break;
				}
				case Protocol.ClientCommandExtUDP.ReaskAck:
				{
					m_RemoteIPEndPoint = (IPEndPoint)m_RemoteEndPoint;
					CClient client = CKernel.ClientsList.GetClient(BitConverter.ToUInt32(m_RemoteIPEndPoint.Address.GetAddressBytes(), 0), 0, 0u, null);
					if (client != null)
					{
						if (packet.Length > 2 && client.VersionUDP > 3)
						{
							packet.Seek(0L, SeekOrigin.Begin);
							client.ProcessChunksStatus(packet, udpConnection: true, null);
						}
						BinaryReader binaryReader = new BinaryReader(packet);
						ushort qR = binaryReader.ReadUInt16();
						client.ProcessUDPReask(qR);
						packet.Close();
						packet = null;
					}
					break;
				}
				case Protocol.ClientCommandExtUDP.QueueFull:
					CKernel.ClientsList.GetClient(BitConverter.ToUInt32(m_RemoteIPEndPoint.Address.GetAddressBytes(), 0), 0, 0u, null)?.ProcessUDPReask(0);
					break;
				case Protocol.ClientCommandExtUDP.FileNotFound:
				{
					CClient client = CKernel.ClientsList.GetClient(BitConverter.ToUInt32(m_RemoteIPEndPoint.Address.GetAddressBytes(), 0), 0, 0u, null);
					if (client != null && client.DownloadElement != null && client.DownloadElement.SourcesList != null)
					{
						client.DownloadElement.SourcesList.RemoveSource(client);
					}
					break;
				}
				case Protocol.ClientCommandExtUDP.CachedBlock:
				{
					CCmdCachedBlock cCmdCachedBlock = new CCmdCachedBlock(packet);
					CClient client = CKernel.ClientsList.GetClient(cCmdCachedBlock.IPClient, 0, 0u, null);
					CKernel.WebCache.AddCachedBlock(cCmdCachedBlock, client);
					break;
				}
				default:
					CLog.Log(Constants.Log.Verbose, "CLI_UNK_UDP_PACKET", command);
					break;
				}
			}
			catch (Exception)
			{
				CLog.Log(Constants.Log.Verbose, "CLI_PAQ_UDP_ERROR", command);
			}
		}

		private void m_ProcessWebCacheUDPPacket(byte command, ref MemoryStream packet)
		{
			try
			{
				Protocol.ClientCommandExtUDP clientCommandExtUDP = (Protocol.ClientCommandExtUDP)command;
				if (clientCommandExtUDP == Protocol.ClientCommandExtUDP.CachedBlock)
				{
					CCmdCachedBlock cCmdCachedBlock = new CCmdCachedBlock(packet);
					CClient client = CKernel.ClientsList.GetClient(cCmdCachedBlock.IPClient, 0, 0u, null);
					CKernel.WebCache.AddCachedBlock(cCmdCachedBlock, client);
				}
				else
				{
					CLog.Log(Constants.Log.Verbose, "CLI_UNK_UDP_PACKET", command);
				}
			}
			catch (Exception)
			{
				CLog.Log(Constants.Log.Verbose, "CLI_PAQ_UDP_ERROR", command);
			}
		}

		private void m_ProcessServerUDPPacket(byte command, ref MemoryStream packet)
		{
			try
			{
				m_RemoteIPEndPoint = (IPEndPoint)m_RemoteEndPoint;
				CServer cServer = CKernel.ServersList[BitConverter.ToUInt32(m_RemoteIPEndPoint.Address.GetAddressBytes(), 0), (ushort)(m_RemoteIPEndPoint.Port - 4)];
				switch ((Protocol.ServerCommandUDP)command)
				{
				case Protocol.ServerCommandUDP.GlobalFoundSources:
					cServer?.ProcessSources(packet);
					break;
				case Protocol.ServerCommandUDP.GlobalSearchResult:
					cServer?.ProcessSearchResultsUDP(packet);
					break;
				case Protocol.ServerCommandUDP.GlobalStateResult:
					cServer?.ProcessPingUDP(packet);
					break;
				case Protocol.ServerCommandUDP.DescriptionResult:
					CKernel.ServersList[BitConverter.ToUInt32(m_RemoteIPEndPoint.Address.GetAddressBytes(), 0), (ushort)m_RemoteIPEndPoint.Port]?.ProcessDescriptionUDP(packet);
					break;
				}
			}
			catch
			{
				CLog.Log(Constants.Log.Verbose, "SRV_PAQ_UDP_ERROR", command);
			}
			packet.Close();
			packet = null;
		}

		public void SendPacketUDP(byte[] packet, IPEndPoint remoteHost)
		{
			try
			{
				m_UDPListenerSocket.SendTo(packet, remoteHost);
			}
			catch
			{
			}
		}
	}
	internal class CLog
	{
		public static void Log(Constants.Log importance, string message)
		{
			if (importance != Constants.Log.Verbose)
			{
				CKernel.NewLogMessage(importance, CKernel.Globalization[message]);
			}
		}

		public static void Log(Constants.Log importance, string message, object[] args)
		{
			if (importance == Constants.Log.Verbose)
			{
				return;
			}
			string format = CKernel.Globalization[message];
			try
			{
				CKernel.NewLogMessage(importance, string.Format(format, args));
			}
			catch
			{
			}
		}

		public static void Log(Constants.Log importance, string message, object arg1)
		{
			if (importance == Constants.Log.Verbose)
			{
				return;
			}
			string format = CKernel.Globalization[message];
			try
			{
				CKernel.NewLogMessage(importance, string.Format(format, arg1));
			}
			catch
			{
			}
		}

		public static void Log(Constants.Log importance, string message, object arg1, object arg2)
		{
			if (importance == Constants.Log.Verbose)
			{
				return;
			}
			string format = CKernel.Globalization[message];
			try
			{
				CKernel.NewLogMessage(importance, string.Format(format, arg1, arg2));
			}
			catch
			{
			}
		}

		public static void Log(Constants.Log importance, string message, object arg1, object arg2, object arg3)
		{
			if (importance == Constants.Log.Verbose)
			{
				return;
			}
			string format = CKernel.Globalization[message];
			try
			{
				CKernel.NewLogMessage(importance, string.Format(format, arg1, arg2, arg3));
			}
			catch
			{
			}
		}
	}
	[Serializable]
	public class CLogClient : StringCollection
	{
		private FileStream m_File;

		private BinaryWriter m_writer;

		public CLogClient()
		{
			string path = Path.Combine(CKernel.DllDirectory, "log.txt");
			m_File = new FileStream(path, FileMode.Create, FileAccess.Write, FileShare.Read);
			m_writer = new BinaryWriter(m_File);
		}

		~CLogClient()
		{
			m_File.Close();
		}

		public void AddLog(string logstring)
		{
			m_writer.Write(DateTime.Now.ToString() + ":" + logstring + "\r\n");
		}

		public void AddLog(string logstring, uint clientID)
		{
			m_writer.Write(DateTime.Now.ToString() + ":" + clientID + " : " + logstring + "\r\n");
		}
	}
	internal class Protocol
	{
		public enum Header : byte
		{
			eDonkey = 227
		}

		public enum ProtocolType : byte
		{
			eDonkey = 227,
			Packet = 212,
			eMule = 197,
			mlDonkey = 0,
			WebCache = 87,
			HTTP = 71,
			HTTPPOST = 80,
			lphant = 32
		}

		public enum ServerCommand : byte
		{
			LoginRequest = 1,
			ServerMessage = 56,
			IDChange = 64,
			GetServerList = 20,
			OfferFiles = 21,
			SearchRequest = 22,
			ServerList = 50,
			SearchResult = 51,
			GetSources = 25,
			QueryMoreResults = 33,
			FoundSources = 66,
			CallBackRequest = 28,
			ServerState = 52,
			ServerIdent = 65,
			CallBackRequested = 53
		}

		public enum ServerCommandUDP : byte
		{
			GlobalStateRequest = 150,
			GlobalStateResult = 151,
			GlobalSearchRequest = 152,
			GlobalSearchRequest2 = 146,
			GlobalSearchResult = 153,
			GlobalGetSources = 154,
			GlobalFoundSources = 155,
			GlobalCallBackRequest = 156,
			DescriptionRequest = 162,
			DescriptionResult = 163
		}

		public enum ClientCommand : byte
		{
			Hello = 1,
			HelloAnswer = 76,
			ChangeClientID = 77,
			FileRequest = 88,
			FileRequestAnswer = 89,
			FileState = 80,
			StartUploadRequest = 84,
			AcceptUploadRequest = 85,
			CancelTransfer = 86,
			OutOfPartRequest = 87,
			ChangeSlot = 91,
			RequestParts = 71,
			SendingPart = 70,
			SetRequestFileID = 79,
			HashSetRequest = 81,
			HashSetAnswer = 82,
			AskSharedFiles = 74,
			AskSharedFilesAnswer = 75,
			Message = 78,
			QueueRank = 92,
			FileRequestAnswerNoFile = 72,
			EndOfDownload = 73,
			HordeSlotRequest = 101,
			CrumbSetRequest = 105,
			CrumbSetResponse = 104
		}

		public enum ClientCommandExt : byte
		{
			eMuleInfo = 1,
			eMuleInfoAnswer = 2,
			QueueRanking = 96,
			SourcesRequest = 129,
			SourcesResult = 130,
			CompressedPart = 64,
			FileDescription = 97,
			Multipacket = 146,
			MultipacketAnswer = 147,
			WebCacheName = 103,
			WebCacheMasterKey = 104,
			CachedBlock = byte.MaxValue
		}

		internal enum ClientCommandExt2 : byte
		{
			StartUploadRequestPartner = 32,
			WebCacheFileMultiblock
		}

		public enum ClientCommandExtUDP : byte
		{
			ReaskFilePing = 144,
			ReaskAck = 145,
			FileNotFound = 146,
			QueueFull = 147,
			CachedBlock = byte.MaxValue
		}

		public enum ClientParameter : byte
		{
			Name = 1,
			Version = 17,
			Port = 15,
			Compression = 32,
			EmuleVersion = 251,
			Emule_MiscOptions1 = 250,
			EmuleUDPPort = 249,
			EmuleCompatOptions = 239,
			WebCacheVersion = 105,
			WebCacheFlags = 106,
			ModVersion = 85
		}

		public enum ServerFlagTCP : uint
		{
			Compression = 1u
		}

		public enum ServerFlagUDP : uint
		{
			GetSources = 1u,
			GetFiles
		}

		public enum Client : byte
		{
			eMule = 0,
			cDonkey = 1,
			lMule = 2,
			aMule = 3,
			Shareaza = 4,
			eMulePlusMod = 5,
			eLePhant = 20,
			eDonkeyHybrid = 50,
			eDonkey = 51,
			mlDonkey = 10,
			eMuleOld = 53,
			WebCache = 54,
			Unknown = 55
		}

		public enum UploadState : byte
		{
			None = 0,
			Pending = 1,
			OnQueue = 2,
			Uploading = 4,
			Banned = 6,
			Error = 7,
			WaitCallBack = 8,
			Connecting = 9,
			LowToLowIP = 10
		}

		public enum DownloadState : byte
		{
			None = 0,
			Downloading = 1,
			OnQueue = 2,
			Connecting = 3,
			WaitCallBack = 4,
			NoNeededParts = 5,
			Banned = 6,
			Error = 7,
			Connected = 9,
			LowToLowIP = 10,
			ReqestHashSet = 11,
			TooManyConnections = 12
		}

		public enum ConnectionReason : byte
		{
			CannotConnect = 1,
			ClosedConnection,
			NullPacket,
			NullID,
			InvalidHeader,
			TimeOut
		}

		public enum ServerTag : byte
		{
			Name = 1,
			Description = 11,
			Ping = 12,
			Preference = 14,
			Fails = 13,
			DynIP = 133,
			LastPing = 134,
			MaxUsers = 135
		}

		public enum ServerMet : byte
		{
			eDonkey = 224,
			eMule = 14
		}

		public enum KnownMet : byte
		{
			eDonkey = 14
		}

		public enum PartMet : byte
		{
			eMule = 224,
			eDonkeyOld = 226,
			eDonkeyNew = 225
		}

		public enum FileTag : byte
		{
			Name = 1,
			Size = 2,
			Type = 3,
			Format = 4,
			LastSeenComplete = 5,
			Transfered = 8,
			GapStart = 9,
			GapEnd = 10,
			PartFileName = 18,
			Priority = 19,
			State = 20,
			Sources = 21,
			Permissions = 22,
			UploadPriority = 23,
			Comment = 80,
			Rating = 81,
			Category = 83,
			CorruptedPart = 112,
			Completed = 48
		}

		public enum FileExtraTags
		{
			Artist,
			Album,
			Title,
			length,
			bitrate,
			codec
		}

		public enum ChunkState : byte
		{
			Complete = 3,
			Completing = 2,
			InProgress = 1,
			Empty = 0,
			Downloading = 4
		}

		public enum FileState : byte
		{
			Ready = 0,
			Pause = 1,
			Stopped = 2,
			Completing = 8,
			Complete = 9
		}

		public enum ParameterType : byte
		{
			Hash = 1,
			String,
			UInt32,
			Float,
			Bool,
			BoolArray,
			Blob,
			UInt16,
			Byte
		}

		public enum WebCacheFlags : uint
		{
			UdpSupport = 2u,
			InfoNeeded = 1u,
			No_OHCBS = 4u
		}

		public enum HTTPStatus
		{
			OK = 200,
			InvalidRange = 416,
			NotFound = 404,
			BadRequest = 400
		}

		public const byte MaxRequestsPerServer = 35;

		public const uint MaxSearchResults = 300u;

		public const byte EDONKEYVERSION = 60;

		public const byte EMULE_PROTOCOL_VERSION = 1;

		public const byte EMULE_VERSION = 48;

		public const uint EMULE_VERSION_MAJOR = 2u;

		public const uint EMULE_VERSION_MIN = 8u;

		public const uint EMULE_VERSION_REVISON = 0u;

		public const uint EMULE_VERSION_COMPLEX = 335814656u;

		public const uint EMULE_VERSION_COMPRESION = 1u;

		public const uint EMULE_VERSION_SOURCEEXCHANGE = 2u;

		public const uint EMULE_VERSION_COMMENTS = 1u;

		public const uint EMULE_VERSION_EXTENDEDREQUEST = 1u;

		public const uint EMULE_VERSION_UDP = 4u;

		public const uint ELEPHANT_VERSION = 8u;

		public const uint ELEPHANT_VERSION_MAJOR = 2u;

		public const byte ET_COMPRESSION = 32;

		public const byte ET_UDPPORT = 33;

		public const byte ET_UDPVER = 34;

		public const byte ET_SOURCEEXCHANGE = 35;

		public const byte ET_COMMENTS = 36;

		public const byte ET_EXTENDEDREQUEST = 37;

		public const byte ET_COMPATIBLECLIENT = 38;

		public const byte ET_MOD_VERSION = 85;

		public const byte ET_ELEPHANTVERSION = 153;

		public const string HordeParameter = "pr";

		public const uint HORDE_VERSION = 1u;

		public const byte MaxParalelConnections = 3;

		public const string FT_MAXSOURCES = "lphantMaxSources";

		public const string FT_COMMENT = "lphantComment";

		public const string FT_RATING = "lphantRating";

		public const uint PartSize = 9728000u;

		public const uint CrumbSize = 486400u;

		public const uint BlockSize = 184320u;

		public const byte ConnectionRetries = 2;

		public const uint LowIDLimit = 16777216u;

		public const int ConnectionTimeOut = 40;

		public const int TransferConnectionTimeOutFactor = 5;

		public const int ReaskServerTCP = 13;

		public const uint ReaskServerUDP = 3000000000u;

		public const int ReaskClient = 20;

		public const long ReaskSameSource = 12000000000L;

		public const long ReaskSourceAtStartUp = 200000000L;

		public const long StartUpPeriod = 1200000000L;

		public const long ReaskSource = 2000000000L;

		public const int ReaskPingUDP = 240;

		public const int ReaskNextTCPFile = 20;

		public const int RetryServerListConnection = 300;

		public const int MinPurgeQueueTime = 45;

		public const int MinClientReask = 21;

		public const int MinClientBan = 15;

		public const int SourcesPerTCPFrame = 15;

		public const float MaxPartners = 0.35f;

		public const int BadPartnerTime = 90;

		public const byte MaxRetriesLowID = 3;

		public const int WecCacheKeyLength = 16;

		public const uint WebCacheVersion = 1095910196u;
	}
	internal class CQueue
	{
		public ArrayList UploadList;

		private ArrayList m_QueueList;

		private Thread m_QueueThread;

		private DateTime m_LastSend;

		private double m_UploadSpeed;

		private ArrayList m_UploadAverages;

		private int m_nSent;

		private int m_EstimatedRate;

		private int m_SumForAverages;

		private DateTime m_LastAcceptedClientTime;

		private int m_Partners;

		private bool m_AddingPartner;

		public int Count => m_QueueList.Count;

		public CClient this[int index] => (CClient)m_QueueList[index];

		public ArrayList List => m_QueueList;

		public float GetUploadSpeed()
		{
			return (float)Math.Round(m_UploadSpeed / 1024.0, 1);
		}

		public CQueue()
		{
			m_QueueList = ArrayList.Synchronized(new ArrayList());
			UploadList = ArrayList.Synchronized(new ArrayList());
			m_UploadAverages = new ArrayList();
			for (int i = 0; i != 100; i++)
			{
				m_UploadAverages.Add(0);
			}
			m_QueueThread = new Thread(m_Process);
			m_QueueThread.Name = "QueueThread";
			m_QueueThread.Start();
			m_LastSend = DateTime.Now;
			m_LastAcceptedClientTime = DateTime.MinValue;
			m_Partners = 0;
			m_AddingPartner = false;
		}

		public ushort RefreshClientUDP(uint IP, ushort UDPPort, ref CClient foundClient)
		{
			foundClient = null;
			lock (m_QueueList.SyncRoot)
			{
				foreach (CClient queue in m_QueueList)
				{
					if (queue.UserID == IP && queue.UDPPort == UDPPort)
					{
						foundClient = queue;
						break;
					}
				}
			}
			if (foundClient != null)
			{
				foundClient.IncUploadRequests();
				foundClient.LastUploadRequest = DateTime.Now;
				return m_GetQueuePosition(foundClient);
			}
			foundClient = CKernel.ClientsList.GetClient(IP, UDPPort);
			if (foundClient != null)
			{
				if (foundClient.UpFileHash != null)
				{
					return AddClient(foundClient);
				}
				return 0;
			}
			return 0;
		}

		public ushort AddClient(CClient Client)
		{
			Client.IncUploadRequests();
			if (m_QueueList.Contains(Client))
			{
				TimeSpan timeSpan = DateTime.Now - Client.LastUploadRequest;
				if (timeSpan < new TimeSpan(0, 10, 0) && timeSpan > new TimeSpan(0, 3, 0))
				{
					RemoveClient(Client);
					CKernel.ClientsList.IsClientNeeded(Client);
					return 0;
				}
				Client.LastUploadRequest = DateTime.Now;
				return m_GetQueuePosition(Client);
			}
			Client.LastUploadRequest = DateTime.Now;
			if (UploadList.Contains(Client))
			{
				return 1;
			}
			int num = CKernel.Preferences.GetInt("QueueLength");
			int num2 = 0;
			if (Client.UploadElement != null)
			{
				num2 = Client.UploadElement.Statistics.QueuedClients;
			}
			if (m_QueueList.Count >= num && !Client.IsFriend && (num2 > 0 || (num2 == 0 && m_QueueList.Count >= num + 15)) && (Client.UploadElement == null || Client.UploadElement.File == null || Client.UploadElement.File.UpPriority != Constants.Priority.VeryHigh || m_QueueList.Count >= num + 50))
			{
				if (Client.SoftwareID == 20)
				{
					return (ushort)m_QueueList.Count;
				}
				return 0;
			}
			m_QueueList.Add(Client);
			if (Client.UploadElement != null)
			{
				Client.UploadElement.Statistics.AddUploadChunksAvaibility(Client.UpFileChunks);
			}
			Client.QueueInTime = DateTime.Now;
			return m_GetQueuePosition(Client);
		}

		private ushort m_GetQueuePosition(CClient Client)
		{
			if (!m_QueueList.Contains(Client))
			{
				return 0;
			}
			ushort num = 1;
			double clientRating = GetClientRating(Client);
			foreach (CClient queue in m_QueueList)
			{
				if (queue != Client && GetClientRating(queue) < clientRating)
				{
					num++;
				}
			}
			return num;
		}

		private void m_RemoveTimedOutCallBacks()
		{
			try
			{
				ArrayList arrayList = null;
				lock (UploadList.SyncRoot)
				{
					try
					{
						foreach (CClient upload in UploadList)
						{
							if (upload.UploadState == Protocol.UploadState.WaitCallBack && upload.CallBackTimedOut)
							{
								if (arrayList == null)
								{
									arrayList = new ArrayList();
								}
								arrayList.Add(upload);
							}
						}
					}
					catch (Exception)
					{
					}
				}
				if (arrayList == null)
				{
					return;
				}
				foreach (CClient item in arrayList)
				{
					item.OnDisconnect(1);
				}
			}
			catch (Exception)
			{
			}
		}

		private int m_GetNumberOfSlots()
		{
			float num = CKernel.Preferences.GetFloat("MaxUploadRate");
			float num2 = ((num <= 9f) ? 2f : ((num <= 15f) ? 3f : ((!(num <= 22f)) ? 5f : 4f)));
			return (int)(num / num2) + (int)((num - GetUploadSpeed()) / num2);
		}

		private bool m_AllowNewUpload()
		{
			if (m_AddingPartner || DateTime.Now - m_LastAcceptedClientTime < new TimeSpan(0, 0, 10))
			{
				return false;
			}
			if (m_QueueList.Count < 1 || (float)UploadList.Count >= (float)m_GetNumberOfSlots())
			{
				return false;
			}
			return true;
		}

		private void m_AcceptNewUpload()
		{
			if (m_AllowNewUpload())
			{
				CClient cClient = SelectNextClient();
				if (cClient != null)
				{
					cClient.StartUpload();
					m_LastAcceptedClientTime = DateTime.Now;
					UploadList.Add(cClient);
					m_QueueList.Remove(cClient);
					CKernel.NewUpload(cClient);
				}
			}
		}

		private void m_Process()
		{
			int millisecondsTimeout = 100;
			Thread.Sleep(1000);
			while (m_QueueThread.IsAlive)
			{
				try
				{
					DateTime now = DateTime.Now;
					m_RemoveTimedOutCallBacks();
					CKernel.ServersList.SearchNextSourcesUDP();
					CKernel.ServersList.SearchNextSourcesTCP();
					CKernel.ServersList.NextPingUDP();
					m_SumForAverages -= (int)m_UploadAverages[0];
					m_UploadAverages.RemoveAt(0);
					m_UploadAverages.Add(m_nSent);
					m_SumForAverages += m_nSent;
					m_UploadSpeed = 10 * m_SumForAverages / m_UploadAverages.Count;
					CKernel.GlobalStatistics.IncSessionUp(m_nSent);
					m_AcceptNewUpload();
					m_nSent = 0;
					if (UploadList.Count == 0)
					{
						millisecondsTimeout = 100;
					}
					else
					{
						int num = 0;
						lock (UploadList.SyncRoot)
						{
							foreach (CClient upload in UploadList)
							{
								if (upload.IsUploadingToWebCache)
								{
									if (upload.WebCacheServerConnection != null && !upload.WebCacheServerConnection.Sending && upload.WebCacheServerConnection.Connected)
									{
										num++;
									}
								}
								else if (upload.connection != null && !upload.connection.Sending && upload.connection.Connected)
								{
									num++;
								}
							}
						}
						if (num == 0)
						{
							m_EstimatedRate -= 200;
							if (m_EstimatedRate < 100)
							{
								m_EstimatedRate = 100;
							}
							num++;
						}
						else
						{
							m_EstimatedRate += 200;
							if (m_EstimatedRate > (int)(CKernel.Preferences.GetFloat("MaxUploadRate") * 102f))
							{
								m_EstimatedRate = (int)(CKernel.Preferences.GetFloat("MaxUploadRate") * 102f);
							}
						}
						int maxSend = m_EstimatedRate / num;
						for (int i = 0; i < UploadList.Count; i++)
						{
							CClient cClient2 = (CClient)UploadList[i];
							m_nSent += cClient2.SendBlockData(maxSend);
						}
						TimeSpan timeSpan = DateTime.Now - now;
						millisecondsTimeout = ((timeSpan.TotalMilliseconds >= 100.0) ? 1 : (100 - (int)timeSpan.TotalMilliseconds));
					}
				}
				catch (Exception ex)
				{
					CLog.Log(Constants.Log.Info, ex.ToString());
				}
				Thread.Sleep(millisecondsTimeout);
			}
		}

		private double GetClientRating(CClient client)
		{
			double num = 1.0;
			double num2 = 1.0;
			TimeSpan timeSpan = DateTime.Now - client.QueueInTime;
			if (client.UploadElement != null && client.UploadElement.File != null)
			{
				switch (client.UploadElement.File.UpPriority)
				{
				case Constants.Priority.VeryLow:
					num = 1.0;
					break;
				case Constants.Priority.Low:
					num = 3.0;
					break;
				case Constants.Priority.Normal:
					num = ((client.UploadElement.SourcesList == null) ? 8.0 : 15.0);
					break;
				case Constants.Priority.High:
					num = 18.0;
					break;
				case Constants.Priority.VeryHigh:
					num = 37.0;
					break;
				}
			}
			if (client.DownloadState == Protocol.DownloadState.Downloading)
			{
				num2 = 1f + client.DownloadSpeed * 20f;
			}
			if (client.IsFriend)
			{
				num2 = 5.0;
			}
			if (num2 == 1.0 && client.DownFileHash != null && client.DownloadState != Protocol.DownloadState.NoNeededParts)
			{
				num2 = ((client.QRDownload >= 100 || client.QRDownload == 0) ? 2.5 : 3.5);
			}
			return timeSpan.TotalSeconds * num * num2;
		}

		private CClient SelectNextClient()
		{
			CClient result = null;
			ArrayList arrayList = new ArrayList();
			double num = 0.0;
			double num2 = 0.0;
			DateTime now = DateTime.Now;
			lock (m_QueueList.SyncRoot)
			{
				foreach (CClient queue in m_QueueList)
				{
					if (now - queue.LastUploadRequest >= new TimeSpan(0, 45, 0))
					{
						arrayList.Add(queue);
						continue;
					}
					if (queue.HasFriendSlot)
					{
						result = queue;
						break;
					}
					num2 = GetClientRating(queue);
					if (num2 > num)
					{
						num = num2;
						result = queue;
					}
				}
			}
			foreach (CClient item in arrayList)
			{
				m_QueueList.Remove(item);
				if (item.UploadElement != null)
				{
					item.UploadElement.Statistics.RemoveUploadChunksAvaibility(item.UpFileChunks);
				}
				CKernel.ClientsList.IsClientNeeded(item);
			}
			return result;
		}

		public bool ContainsClient(CClient cliente)
		{
			if (!m_QueueList.Contains(cliente))
			{
				return UploadList.Contains(cliente);
			}
			return true;
		}

		public void Clean(bool stop)
		{
			if (stop)
			{
				m_QueueThread.Abort();
			}
			m_QueueList.Clear();
			UploadList.Clear();
		}

		public void RemoveClient(CClient client)
		{
			if (client.UploadElement != null)
			{
				client.UploadElement.Statistics.RemoveUploadChunksAvaibility(client.UpFileChunks);
			}
			m_QueueList.Remove(client);
		}

		public void RemoveUpload(CClient Client, bool enqueue)
		{
			if (!UploadList.Contains(Client))
			{
				return;
			}
			if (enqueue && (float)CKernel.Queue.UploadList.Count - 1f >= (float)m_GetNumberOfSlots())
			{
				Client.QueueInTime = DateTime.Now;
				UploadList.Remove(Client);
				AddClient(Client);
				Client.UploadState = Protocol.UploadState.OnQueue;
				if (Client.IsPartner && m_Partners > 0)
				{
					m_Partners--;
				}
				return;
			}
			UploadList.Remove(Client);
			if (Client.UploadElement != null)
			{
				Client.UploadElement.Statistics.RemoveUploadChunksAvaibility(Client.UpFileChunks);
			}
			if (Client.IsPartner && m_Partners > 0)
			{
				m_Partners--;
			}
			Client.UploadState = Protocol.UploadState.None;
		}

		public bool AllowNewParner()
		{
			return m_Partners == 0 || (float)m_Partners < (float)m_GetNumberOfSlots() * 0.35f;
		}

		public void AddPartner(CClient client)
		{
			if (!AllowNewParner())
			{
				return;
			}
			m_AddingPartner = true;
			if (UploadList.Count >= m_GetNumberOfSlots())
			{
				for (int i = 0; i < UploadList.Count; i++)
				{
					CClient cClient = (CClient)UploadList[i];
					if (!cClient.IsPartner && !cClient.IsUploadingToWebCache)
					{
						cClient.CancelUploadTransfer(enqueue: true);
						CLog.Log(Constants.Log.Verbose, "kicked " + cClient.UserName + " to allow new partner");
						break;
					}
				}
			}
			if (client != null)
			{
				client.IsPartner = true;
				m_Partners++;
				client.StartUpload();
				m_LastAcceptedClientTime = DateTime.Now;
				UploadList.Add(client);
				m_QueueList.Remove(client);
				CKernel.NewUpload(client);
			}
			m_AddingPartner = false;
		}

		public CClient GetUploadingSource(uint ID, ushort port, uint serverIP, byte[] ClientHash)
		{
			return CKernel.GetClient(UploadList, ID, port, serverIP, ClientHash);
		}
	}
	internal class CRemoting
	{
		private TcpServerChannel m_lPhantChannel;

		private int puerto;

		private string[] IPPermitida;

		public string[] GetIPPermitida()
		{
			return IPPermitida;
		}

		public CRemoting()
		{
			//IL_00dc: Unknown result type (might be due to invalid IL or missing references)
			//IL_00e6: Expected O, but got Unknown
			puerto = CKernel.Preferences.GetInt("RemoteControlPort", 4670);
			IPPermitida = CKernel.Preferences.GetStringArray("AllowedIP");
			Hashtable hashtable = new Hashtable
			{
				{ "name", "eLePhantService" },
				{ "priority", "10" },
				{ "port", puerto },
				{ "supressChannelData", true },
				{ "useIpAddress", true },
				{ "rejectRemoteRequests", false }
			};
			Hashtable properties = new Hashtable
			{
				{ "includeVersions", true },
				{ "typeFilterLevel", "Full" }
			};
			Hashtable providerData = new Hashtable();
			eLePhantServerSinkProvider eLePhantServerSinkProvider2 = new eLePhantServerSinkProvider(properties, providerData);
			m_lPhantChannel = new TcpServerChannel((IDictionary)hashtable, (IServerChannelSinkProvider)(object)eLePhantServerSinkProvider2);
			ChannelServices.RegisterChannel((IChannel)(object)m_lPhantChannel);
			RemotingConfiguration.RegisterWellKnownServiceType(typeof(CInterfaceGateway), "InterfazRemota", (WellKnownObjectMode)1);
		}

		~CRemoting()
		{
			ChannelServices.UnregisterChannel((IChannel)(object)m_lPhantChannel);
			RemotingConfiguration.Configure((string)null);
		}
	}
	[Serializable]
	internal class eLePhantServerSinkProvider : IServerChannelSinkProvider
	{
		private IServerChannelSinkProvider m_nextIServerChannelSink = null;

		private Hashtable m_Properties = new Hashtable();

		private Hashtable m_ProviderData = new Hashtable();

		private TypeFilterLevel m_TypeFilterLevel = TypeFilterLevel.Full;

		private IChannelReceiver m_ChannelReceiver = null;

		private IServerChannelSink m_nextSink = null;

		private IChannelDataStore m_ChannelData = null;

		public IServerChannelSinkProvider Next
		{
			get
			{
				return m_nextIServerChannelSink;
			}
			set
			{
				m_nextIServerChannelSink = value;
			}
		}

		public TypeFilterLevel TypeFilterLevel
		{
			get
			{
				return m_TypeFilterLevel;
			}
			set
			{
				m_TypeFilterLevel = value;
			}
		}

		public eLePhantServerSinkProvider()
		{
			//IL_0062: Unknown result type (might be due to invalid IL or missing references)
			//IL_006c: Expected O, but got Unknown
			m_Properties.Add("includeVersions", true);
			m_nextIServerChannelSink = (IServerChannelSinkProvider)new BinaryServerFormatterSinkProvider((IDictionary)m_Properties, (ICollection)m_ProviderData);
		}

		public eLePhantServerSinkProvider(Hashtable Properties, Hashtable ProviderData)
		{
			//IL_0060: Unknown result type (might be due to invalid IL or missing references)
			//IL_006a: Expected O, but got Unknown
			if (Properties != null)
			{
				m_Properties = Properties;
			}
			if (ProviderData != null)
			{
				m_ProviderData = ProviderData;
			}
			m_nextIServerChannelSink = (IServerChannelSinkProvider)new BinaryServerFormatterSinkProvider((IDictionary)m_Properties, (ICollection)m_ProviderData);
		}

		public IServerChannelSink CreateSink(IChannelReceiver channel)
		{
			//IL_001e: Unknown result type (might be due to invalid IL or missing references)
			//IL_0028: Expected O, but got Unknown
			m_ChannelReceiver = channel;
			IServerChannelSink val = null;
			if (m_nextIServerChannelSink == null)
			{
				Next = (IServerChannelSinkProvider)new BinaryServerFormatterSinkProvider((IDictionary)m_Properties, (ICollection)m_ProviderData);
			}
			val = m_nextIServerChannelSink.CreateSink(channel);
			if (m_nextSink == null)
			{
				m_nextSink = (IServerChannelSink)(object)new eLePhantServerChannelSink((IServerChannelSinkProvider)(object)this, channel, val);
				return m_nextSink;
			}
			return (IServerChannelSink)(object)new eLePhantServerChannelSink((IServerChannelSinkProvider)(object)this, channel, val);
		}

		public void GetChannelData(IChannelDataStore channelData)
		{
			m_ChannelData = channelData;
		}

		public IChannelDataStore GetChannelData()
		{
			return m_ChannelData;
		}
	}
	[Serializable]
	internal class eLePhantServerChannelSink : BaseChannelObjectWithProperties, IServerChannelSink, IChannelSinkBase
	{
		private IServerChannelSink m_NextIServerChannelSink = null;

		private eLePhantServerSinkProvider m_Provider = null;

		private IChannelReceiver m_channel = null;

		private CompressionType m_CompressionMethod = (CompressionType)Enum.Parse(typeof(CompressionType), (string)CKernel.Preferences.GetProperty("CompressionMethod"));

		public IServerChannelSink NextChannelSink => m_NextIServerChannelSink;

		public eLePhantServerChannelSink(IServerChannelSinkProvider Provider, IChannelReceiver channel)
		{
			//IL_0052: Unknown result type (might be due to invalid IL or missing references)
			//IL_0058: Expected O, but got Unknown
			IServerChannelSink nextobject = (IServerChannelSink)new BinaryServerFormatterSink((Protocol)1, NextChannelSink, channel);
			if (channel != null)
			{
				m_channel = channel;
			}
			if (Provider != null)
			{
				m_Provider = Provider as eLePhantServerSinkProvider;
			}
			m_NextIServerChannelSink = (IServerChannelSink)(object)new eLePhantServerChannelSink(Provider, channel, nextobject);
		}

		public eLePhantServerChannelSink(IServerChannelSinkProvider Provider, IChannelReceiver channel, object nextobject)
		{
			//IL_0083: Unknown result type (might be due to invalid IL or missing references)
			//IL_008d: Expected O, but got Unknown
			if (channel != null)
			{
				m_channel = channel;
			}
			if (Provider != null)
			{
				m_Provider = Provider as eLePhantServerSinkProvider;
			}
			if (nextobject != null)
			{
				m_NextIServerChannelSink = (IServerChannelSink)((nextobject is IServerChannelSink) ? nextobject : null);
				if (m_NextIServerChannelSink == null)
				{
					m_NextIServerChannelSink = (IServerChannelSink)new BinaryServerFormatterSink((Protocol)1, NextChannelSink, channel);
				}
			}
		}

		public Stream GetResponseStream(IServerResponseChannelSinkStack sinkStack, object state, IMessage msg, ITransportHeaders headers)
		{
			return m_NextIServerChannelSink.GetResponseStream(sinkStack, state, msg, headers);
		}

		public ServerProcessing ProcessMessage(IServerChannelSinkStack sinkStack, IMessage requestMsg, ITransportHeaders requestHeaders, Stream requestStream, out IMessage responseMsg, out ITransportHeaders responseHeaders, out Stream responseStream)
		{
			//IL_000d: Unknown result type (might be due to invalid IL or missing references)
			//IL_0087: Expected O, but got Unknown
			//IL_008b: Unknown result type (might be due to invalid IL or missing references)
			//IL_0095: Expected O, but got Unknown
			//IL_0090: Unknown result type (might be due to invalid IL or missing references)
			//IL_0096: Expected O, but got Unknown
			//IL_00f8: Unknown result type (might be due to invalid IL or missing references)
			//IL_0102: Expected O, but got Unknown
			//IL_00fd: Unknown result type (might be due to invalid IL or missing references)
			//IL_0103: Expected O, but got Unknown
			//IL_0103: Unknown result type (might be due to invalid IL or missing references)
			//IL_007e: Unknown result type (might be due to invalid IL or missing references)
			//IL_0083: Unknown result type (might be due to invalid IL or missing references)
			responseMsg = null;
			responseHeaders = null;
			responseStream = null;
			ServerProcessing result = (ServerProcessing)0;
			object state = null;
			IPAddress iPAddress = (IPAddress)requestHeaders[(object)"__IPAddress"];
			if (checkip(iPAddress.ToString()))
			{
				if (!requestStream.CanWrite)
				{
					AbrirStream(ref requestStream, Convert.ToInt32((string)requestHeaders[(object)"TamañoComprimido"]));
				}
				ProcessRequest(requestMsg, requestHeaders, ref requestStream, ref state);
				try
				{
					if ((bool)state)
					{
						result = NextChannelSink.ProcessMessage(sinkStack, requestMsg, requestHeaders, requestStream, ref responseMsg, ref responseHeaders, ref responseStream);
					}
				}
				catch (RemotingException ex)
				{
					RemotingException ex2 = ex;
					responseMsg = (IMessage)new ReturnMessage((Exception)(object)ex2, (IMethodCallMessage)requestMsg);
				}
				if (!responseStream.CanWrite)
				{
					AbrirStream(ref responseStream, Convert.ToInt32((string)responseMsg.Properties["TamañoComprimido"]));
				}
				ProcessResponse(responseMsg, responseHeaders, ref responseStream, state);
			}
			else
			{
				Exception ex3 = new Exception($"{m_Provider.ToString()}:IP nonallowed.");
				responseMsg = (IMessage)new ReturnMessage(ex3, (IMethodCallMessage)requestMsg);
			}
			return result;
		}

		public void AsyncProcessResponse(IServerResponseChannelSinkStack sinkStack, object state, IMessage msg, ITransportHeaders headers, Stream stream)
		{
			//IL_0052: Expected O, but got Unknown
			if (!stream.CanWrite)
			{
				try
				{
					AbrirStream(ref stream);
				}
				catch
				{
					AbrirStream(ref stream, Convert.ToInt32((string)msg.Properties["TamañoComprimido"]));
				}
			}
			ProcessResponse(msg, headers, ref stream, state);
			try
			{
				sinkStack.AsyncProcessResponse(msg, headers, stream);
			}
			catch (RemotingException ex)
			{
				RemotingException ex2 = ex;
				Console.Write(((Exception)(object)ex2).Message);
			}
		}

		private void ProcessRequest(IMessage message, ITransportHeaders headers, ref Stream stream, ref object state)
		{
			//IL_00f9: Unknown result type (might be due to invalid IL or missing references)
			//IL_0103: Expected O, but got Unknown
			//IL_00fe: Unknown result type (might be due to invalid IL or missing references)
			//IL_0105: Expected O, but got Unknown
			//IL_00b8: Unknown result type (might be due to invalid IL or missing references)
			//IL_00c2: Expected O, but got Unknown
			//IL_00bd: Unknown result type (might be due to invalid IL or missing references)
			//IL_00c4: Expected O, but got Unknown
			state = true;
			if (!((string)headers[(object)"edonkeyCompress"] == "Yes"))
			{
				return;
			}
			CompressionType compressionType = CompressionType.Zip;
			int num = Convert.ToInt32(headers[(object)"CompressionType"]);
			if (Enum.GetName(typeof(CompressionType), num) != null)
			{
				compressionType = (CompressionType)num;
				Descompresion descompresion = new Descompresion(stream, compressionType, Convert.ToUInt32(headers[(object)"Tamaño"]));
				Stream toStream = descompresion.ToStream;
				if (toStream != null)
				{
					headers[(object)"CompressionType"] = null;
					headers[(object)"edonkeyCompress"] = null;
					stream = toStream;
				}
				else
				{
					stream = null;
					Exception ex = new Exception($"{m_Provider.ToString()}:Error, could not be decompressed.");
					IMessage graph = (IMessage)new ReturnMessage(ex, (IMethodCallMessage)message);
					BinaryFormatter binaryFormatter = new BinaryFormatter();
					binaryFormatter.Serialize(stream, graph);
				}
			}
			else
			{
				stream = null;
				Exception ex2 = new Exception($"{m_Provider.ToString()}:Error, unknown method of compression.");
				IMessage graph2 = (IMessage)new ReturnMessage(ex2, (IMethodCallMessage)message);
				BinaryFormatter binaryFormatter2 = new BinaryFormatter();
				binaryFormatter2.Serialize(stream, graph2);
			}
		}

		private void ProcessResponse(IMessage message, ITransportHeaders headers, ref Stream stream, object state)
		{
			if (state != null && headers != null)
			{
				Compresion compresion = new Compresion(stream, m_CompressionMethod);
				Stream toStream = compresion.ToStream;
				if (toStream != null && toStream.Length < stream.Length)
				{
					headers[(object)"edonkeyCompress"] = "Yes";
					headers[(object)"TamañoComprimido"] = toStream.Length;
					headers[(object)"Tamaño"] = stream.Length;
					headers[(object)"CompressionType"] = (int)compresion.CompressionProvider;
					stream = toStream;
				}
			}
		}

		private void AbrirStream(ref Stream stream)
		{
			AbrirStream(ref stream, (int)stream.Length);
		}

		private void AbrirStream(ref Stream stream, int tamaño)
		{
			MemoryStream memoryStream = new MemoryStream(tamaño);
			byte[] buffer = new byte[tamaño];
			stream.Read(buffer, 0, tamaño);
			memoryStream.Write(buffer, 0, tamaño);
			stream = null;
			stream = memoryStream;
		}

		private bool checkip(string IP)
		{
			string[] array = (string[])CKernel.Preferences.GetProperty("AllowedIP");
			for (int i = 0; i < array.Length; i++)
			{
				if (array[i] == IP)
				{
					return true;
				}
				if (array[i] == "255.255.255.255")
				{
					return true;
				}
			}
			return false;
		}
	}
	internal class CFileFound
	{
		public string Hash;

		public string Name;

		public uint Size;

		public uint Avaibility;

		public string Codec;

		public uint BitRate;

		public string Length;

		public bool Complete;

		public uint nComplete;

		public Hashtable Sources;

		public Constants.SearchResultState ResultState;

		public StringCollection OtherNames;

		public CFileFound(string in_Hash, string in_Name, uint in_Size, uint in_Avaibility, string in_codec, string in_length, uint in_bitrate, uint in_complete, uint in_ip, ushort in_port)
		{
			Hash = in_Hash;
			Name = in_Name;
			Size = in_Size;
			Avaibility = in_Avaibility;
			Codec = in_codec;
			BitRate = in_bitrate;
			Length = in_length;
			Complete = in_complete != 0;
			nComplete = in_complete;
			OtherNames = new StringCollection();
			OtherNames.Add(Name);
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(in_Hash)];
			if (cElement == null)
			{
				ResultState = Constants.SearchResultState.New;
			}
			else if (cElement.File.FileStatus == Protocol.FileState.Complete)
			{
				ResultState = Constants.SearchResultState.AlreadyDownloaded;
			}
			else
			{
				ResultState = Constants.SearchResultState.AlreadyDownloading;
			}
			if (in_ip > 16777216 && in_port > 0 && in_port < ushort.MaxValue)
			{
				Sources = new Hashtable();
				Sources.Add(in_ip, in_port);
				if (cElement != null && cElement.File.FileStatus == Protocol.FileState.Ready)
				{
					CKernel.ClientsList.AddClientToFile(in_ip, in_port, 0u, 0, cElement.File.FileHash);
				}
			}
		}

		public void UpdateFile(uint in_Avaibility, string in_Name, string in_codec, string in_length, uint in_bitrate, uint in_complete, uint in_ip, ushort in_port)
		{
			Avaibility += in_Avaibility;
			Complete = Complete || in_complete != 0;
			nComplete += in_complete;
			if (!OtherNames.Contains(in_Name))
			{
				OtherNames.Add(in_Name);
			}
			if ((Length == null || Length.Length == 0) && in_length.Length > 0)
			{
				Length = in_length;
			}
			if (Codec.Length == 0 && in_codec.Length > 0)
			{
				Codec = in_codec;
			}
			if (BitRate == 0 && in_bitrate != 0)
			{
				BitRate = in_bitrate;
			}
			if (in_ip > 16777216 && in_port > 0 && in_port < ushort.MaxValue)
			{
				if (Sources == null)
				{
					Sources = new Hashtable();
				}
				if (!Sources.Contains(in_ip))
				{
					Sources.Add(in_ip, in_port);
				}
				CElement cElement = CKernel.FilesList[CKernel.StringToHash(Hash)];
				if (cElement != null && cElement.File.FileStatus == Protocol.FileState.Ready)
				{
					CKernel.ClientsList.AddClientToFile(in_ip, in_port, 0u, 0, cElement.File.FileHash);
				}
			}
		}

		public void AddSourcesToFile()
		{
			if (Sources == null || Sources.Count == 0)
			{
				return;
			}
			CElement cElement = CKernel.FilesList[CKernel.StringToHash(Hash)];
			if (cElement == null || cElement.File.FileStatus != Protocol.FileState.Ready)
			{
				return;
			}
			stDatosFuente[] array = new stDatosFuente[Sources.Count];
			int num = 0;
			foreach (object key in Sources.Keys)
			{
				uint num2 = (uint)key;
				array[num].IP = num2;
				array[num].Port = (ushort)Sources[num2];
				num++;
			}
			CKernel.ClientsList.AddClientsToFile(array, CKernel.StringToHash(Hash));
		}

		public string ToLink()
		{
			return "ed2k://|file|" + Name + "|" + Size + "|" + Hash + "|/";
		}
	}
	internal class CSearcher : Hashtable
	{
		private int m_ServerIndex;

		private MemoryStream m_TCPPacket;

		private MemoryStream m_UDPPacket;

		private uint m_sources;

		private bool m_SearchCanceled;

		private bool m_IsClientSearch;

		private bool m_Searching;

		public void CancelSearch()
		{
			m_SearchCanceled = true;
		}

		public CSearcher(string searchString, bool matchAnyWords, string type, uint maxSize, uint minSize, uint avaibility, string exclude)
		{
			m_TCPPacket = new MemoryStream();
			m_UDPPacket = new MemoryStream();
			m_sources = 0u;
			m_IsClientSearch = false;
			m_SearchCanceled = false;
			m_Searching = true;
			new CServerRequestSearch(m_TCPPacket, searchString, matchAnyWords, type, maxSize, minSize, avaibility, exclude, esUDP: false);
			new CServerRequestSearch(m_UDPPacket, searchString, matchAnyWords, type, maxSize, minSize, avaibility, exclude, esUDP: true);
			CKernel.ServersList.ActiveServer.SendTCPSearch(m_TCPPacket, this);
		}

		public CSearcher()
		{
			m_IsClientSearch = true;
			m_Searching = false;
		}

		public void ExtendSearch()
		{
			if (!m_IsClientSearch)
			{
				if (CKernel.ServersList.Count > m_ServerIndex && CKernel.ServersList[m_ServerIndex] != CKernel.ServersList.ActiveServer)
				{
					CServer cServer = CKernel.ServersList[m_ServerIndex];
					cServer.SendUDPSearch(m_UDPPacket, this);
				}
				m_ServerIndex++;
				if (m_ServerIndex >= CKernel.ServersList.Count)
				{
					m_ServerIndex = 0;
				}
			}
		}

		public void AddFileFound(byte[] Hash, string name, uint size, uint avaibility, string codec, string length, uint bitrate, uint complete, uint ip, ushort port)
		{
			try
			{
				string text = CKernel.HashToString(Hash);
				m_sources += avaibility;
				if (ContainsKey(text))
				{
					CFileFound cFileFound = (CFileFound)this[text];
					cFileFound.UpdateFile(avaibility, name, codec, length, bitrate, complete, ip, port);
					CKernel.SearchFileModified(cFileFound, (int)CKernel.Searchs.GetKey(CKernel.Searchs.IndexOfValue(this)));
				}
				else
				{
					CFileFound cFileFound2 = new CFileFound(text, name, size, avaibility, codec, length, bitrate, complete, ip, port);
					Add(text, cFileFound2);
					CKernel.NewFileFound(cFileFound2, (int)CKernel.Searchs.GetKey(CKernel.Searchs.IndexOfValue(this)));
				}
			}
			catch (Exception)
			{
				CKernel.SearchEnded((int)CKernel.Searchs.GetKey(CKernel.Searchs.IndexOfValue(this)));
			}
		}

		public void OnTCPSearchEnded()
		{
			if (CKernel.Preferences.GetBool("AutoExtendSearch") && m_sources < 300 && !m_IsClientSearch && m_Searching)
			{
				m_ServerIndex = 0;
				for (uint num = 0u; num < CKernel.ServersList.Count; num++)
				{
					if (m_sources > 300)
					{
						break;
					}
					if (m_SearchCanceled)
					{
						break;
					}
					ExtendSearch();
					Thread.Sleep(250);
					CKernel.NewSearchProgress((int)((float)num / (float)CKernel.ServersList.Count * 100f), (int)CKernel.Searchs.GetKey(CKernel.Searchs.IndexOfValue(this)));
				}
				if (m_ServerIndex >= CKernel.ServersList.Count)
				{
					m_ServerIndex = 0;
				}
			}
			m_Searching = false;
			if (CKernel.Searchs.IndexOfValue(this) >= 0)
			{
				CKernel.SearchEnded((int)CKernel.Searchs.GetKey(CKernel.Searchs.IndexOfValue(this)));
			}
		}
	}
	internal class CServer
	{
		private uint m_IP;

		private ushort m_Port;

		private string m_Name;

		private string m_Description;

		private Constants.ServerPriority m_Preference;

		private uint m_LastPingTime;

		private string m_DynamicIP;

		private uint m_nFails;

		private uint m_MaxUsers;

		private uint m_Users;

		private uint m_Files;

		private CSearcher m_LastSearcher;

		private string m_Message;

		private DateTime m_PingTime;

		private uint m_RndPingValue;

		private IPEndPoint m_EPRemote;

		private IPEndPoint m_EPUDPRemote;

		private uint m_TCPflags;

		private CedonkeyServerConexion m_ServerConnection;

		private long m_LastConnection;

		private bool m_Connected;

		private uint m_UserID;

		private bool m_IsHighID;

		private bool m_DisconectedByUser;

		private ushort m_MainPort;

		private bool m_AllFilesPublished;

		private DateTime m_LastPublishedTime;

		private uint m_LastFilePublishedIndex;

		public string Name
		{
			get
			{
				if (m_Name != "")
				{
					return m_Name;
				}
				return new IPAddress(IP).ToString();
			}
		}

		public uint IP => m_IP;

		public ushort Port => m_Port;

		public ushort MainPort
		{
			get
			{
				if (m_MainPort > 0)
				{
					return m_MainPort;
				}
				return m_Port;
			}
			set
			{
				m_MainPort = value;
			}
		}

		public uint TCPFlags
		{
			get
			{
				return m_TCPflags;
			}
			set
			{
				m_TCPflags = value;
			}
		}

		public IPEndPoint RemoteEndPoint => m_EPRemote;

		public uint Fails => m_nFails;

		public string Description => m_Description;

		public uint Users => m_Users;

		public uint Files => m_Files;

		public bool SupportCompression => (m_TCPflags & 1) != 0;

		public string Message => m_Message;

		public long LastConnection
		{
			get
			{
				return m_LastConnection;
			}
			set
			{
				m_LastConnection = value;
			}
		}

		public bool Connected
		{
			get
			{
				return m_Connected;
			}
			set
			{
				m_Connected = value;
			}
		}

		public Constants.ServerPriority Priority
		{
			get
			{
				return m_Preference;
			}
			set
			{
				CKernel.ServersList.Sort();
				m_Preference = value;
			}
		}

		public uint UserID
		{
			get
			{
				return m_UserID;
			}
			set
			{
				m_UserID = value;
			}
		}

		public bool IsHighID
		{
			get
			{
				return m_IsHighID;
			}
			set
			{
				m_IsHighID = value;
			}
		}

		public bool DisconectedByUser
		{
			get
			{
				return m_DisconectedByUser;
			}
			set
			{
				m_DisconectedByUser = value;
			}
		}

		public bool AllFilesPublished
		{
			get
			{
				return m_AllFilesPublished;
			}
			set
			{
				if (!value)
				{
					m_LastFilePublishedIndex = 0u;
				}
				m_AllFilesPublished = value;
			}
		}

		public DateTime LastPublishedTime => m_LastPublishedTime;

		public CSearcher LastSearch => m_LastSearcher;

		public uint LastPingTime => m_LastPingTime;

		public CServer(uint in_IP, ushort in_Port)
		{
			new IPAddress(in_IP);
			m_Name = "";
			Initialize(in_IP, in_Port);
		}

		public CServer(string strIP, ushort in_Port)
		{
			IPAddress iPAddress = IPAddress.Parse(strIP);
			m_Name = strIP;
			Initialize(BitConverter.ToUInt32(iPAddress.GetAddressBytes(), 0), in_Port);
		}

		private void Initialize(uint in_IP, ushort in_Port)
		{
			m_IP = in_IP;
			m_Port = in_Port;
			m_Description = "";
			m_DynamicIP = "";
			m_Files = 0u;
			m_Users = 0u;
			m_MaxUsers = 0u;
			m_LastPingTime = 0u;
			m_nFails = 0u;
			m_MainPort = 0;
			m_Connected = false;
			m_EPRemote = new IPEndPoint(m_IP, m_Port);
			m_EPUDPRemote = new IPEndPoint(m_IP, m_Port + 4);
			m_DisconectedByUser = false;
			m_AllFilesPublished = false;
			m_LastPublishedTime = DateTime.MinValue;
			m_LastFilePublishedIndex = 0u;
		}

		public uint IncFails(byte reason)
		{
			if (CKernel.ServersList.ConnectionFailed(this, reason))
			{
				string arg = "";
				switch ((Protocol.ConnectionReason)reason)
				{
				case Protocol.ConnectionReason.CannotConnect:
					arg = CKernel.Globalization["SRV_DOWN"];
					break;
				case Protocol.ConnectionReason.ClosedConnection:
					arg = CKernel.Globalization["SRV_DISCONNECTED"];
					break;
				case Protocol.ConnectionReason.NullPacket:
					arg = CKernel.Globalization["SRV_FULL"];
					break;
				case Protocol.ConnectionReason.NullID:
					arg = CKernel.Globalization["SRV_FULL"];
					break;
				case Protocol.ConnectionReason.InvalidHeader:
					arg = CKernel.Globalization["SRV_FULL"];
					break;
				}
				CLog.Log(Constants.Log.Info, "SRV_NOTCONNECT", Name, arg);
				if (reason == 1 && m_IP != 4092917187u)
				{
					m_nFails++;
				}
			}
			m_ServerConnection = null;
			m_AllFilesPublished = false;
			m_LastPublishedTime = DateTime.MinValue;
			m_LastFilePublishedIndex = 0u;
			return m_nFails;
		}

		public void ResetFails()
		{
			m_nFails = 0u;
		}

		public void SetMessage(byte[] buffer)
		{
			BinaryReader binaryReader = new BinaryReader(new MemoryStream(buffer));
			ushort count = binaryReader.ReadUInt16();
			m_Message = new string(binaryReader.ReadChars(count));
			if (m_UserID != 0)
			{
				CLog.Log(Constants.Log.Info, m_Message);
			}
		}

		public void Connect()
		{
			CLog.Log(Constants.Log.Info, "SRV_CONNECTING", Name);
			if (m_ServerConnection != null)
			{
				m_ServerConnection.CloseConnection();
			}
			m_ServerConnection = new CedonkeyServerConexion(this);
			m_ServerConnection.Connect();
		}

		public void SendHello()
		{
			if (m_ServerConnection != null)
			{
				MemoryStream buffer = new MemoryStream();
				new CServerHello(buffer);
				m_ServerConnection.SendPacket(buffer);
			}
		}

		public bool ConnectionReady()
		{
			m_DisconectedByUser = false;
			if (CKernel.ServersList.ActiveServer != null)
			{
				if (m_ServerConnection != null)
				{
					m_UserID = 0u;
					m_ServerConnection.CloseConnection();
				}
				return false;
			}
			CLog.Log(Constants.Log.Info, "SRV_CONNECTED", Name);
			CKernel.ServersList.ActiveServer = this;
			m_LastFilePublishedIndex = 0u;
			PublishSharedFiles();
			MemoryStream buffer = new MemoryStream();
			new CServerServerList(buffer);
			if (m_ServerConnection != null)
			{
				m_ServerConnection.SendPacket(buffer);
			}
			CKernel.ServersList.NextTCPSourcesSearch = DateTime.Now + new TimeSpan(0, 0, 5);
			return true;
		}

		public void Disconnect()
		{
			if (m_ServerConnection != null)
			{
				m_UserID = 0u;
				m_DisconectedByUser = true;
				m_ServerConnection.CloseConnection();
			}
		}

		public void UpdateState(byte[] packet)
		{
			if (packet.Length == 8)
			{
				CServerStatus cServerStatus = new CServerStatus(new MemoryStream(packet));
				m_Users = cServerStatus.Users;
				m_Files = cServerStatus.Files;
			}
		}

		public void ProcessDescription(byte[] packet)
		{
			if (packet.Length >= 38)
			{
				CServerDescription cServerDescription = new CServerDescription(new MemoryStream(packet));
				m_Name = cServerDescription.Name;
				m_Description = cServerDescription.Description;
			}
		}

		public void ProcessServerList(byte[] packet)
		{
			if (CKernel.Preferences.GetBool("UpdateServerListFromServer"))
			{
				CServerServerList cServerServerList = new CServerServerList(new MemoryStream(packet), CKernel.ServersList);
				CLog.Log(Constants.Log.Info, "SRV_RECEIVED", cServerServerList.NewServers);
			}
		}

		public void RequestCallBack(uint ID)
		{
			if (Connected)
			{
				MemoryStream buffer = new MemoryStream();
				new CServerRequestCallback(ID, buffer);
				if (m_ServerConnection != null)
				{
					m_ServerConnection.SendPacket(buffer);
				}
			}
		}

		public void ProcessCallBackResponse(byte[] packet)
		{
			MemoryStream memoryStream = new MemoryStream(packet);
			CServerCallbackResponse cServerCallbackResponse = new CServerCallbackResponse(memoryStream);
			memoryStream.Close();
			CKernel.ClientsList.AddClient(cServerCallbackResponse.IP, cServerCallbackResponse.Port, 0u, null, 0, null)?.Connect();
		}

		public void PublishSharedFiles()
		{
			m_LastPublishedTime = DateTime.Now;
			MemoryStream packet = new MemoryStream();
			CServerPublishFiles cServerPublishFiles = new CServerPublishFiles(packet, CKernel.FilesList, m_LastFilePublishedIndex);
			m_LastFilePublishedIndex = cServerPublishFiles.LastFilePublished + 1;
			if (m_LastFilePublishedIndex >= CKernel.FilesList.Count - 1)
			{
				m_AllFilesPublished = true;
			}
			if (SupportCompression)
			{
				new CCompressedPacket(ref packet);
			}
			if (m_ServerConnection != null)
			{
				m_ServerConnection.SendPacket(packet);
			}
		}

		public void PublishSharedFile(CElement Element)
		{
			MemoryStream packet = new MemoryStream();
			new CServerPublishFiles(packet, Element);
			if (SupportCompression)
			{
				new CCompressedPacket(ref packet);
			}
			if (m_ServerConnection != null)
			{
				m_ServerConnection.SendPacket(packet);
			}
		}

		public void RequestSources(byte[] FileHash, uint fileSize)
		{
			MemoryStream buffer = new MemoryStream();
			new CServerAskSources(FileHash, fileSize, buffer);
			if (m_ServerConnection != null)
			{
				m_ServerConnection.SendPacket(buffer);
			}
		}

		public void RequestSources(ArrayList FileHashes)
		{
			MemoryStream buffer = new MemoryStream();
			foreach (byte[] FileHash in FileHashes)
			{
				new CServerAskSources(FileHash, CKernel.FilesList[FileHash].File.FileSize, buffer);
			}
			if (m_ServerConnection != null)
			{
				m_ServerConnection.SendPacket(buffer);
			}
		}

		public void RequestSourcesUDP(byte[] FileHash)
		{
			MemoryStream buffer = new MemoryStream();
			new CServerAskSourcesUDP(FileHash, buffer);
			m_SendPacketUDP(buffer);
		}

		public void RequestSourcesUDP(ArrayList hashes)
		{
			MemoryStream buffer = new MemoryStream();
			new CServerAskSourcesUDP(hashes, buffer);
			m_SendPacketUDP(buffer);
		}

		public void RequestCallBackUDP(uint ID)
		{
			MemoryStream buffer = new MemoryStream();
			new CServerRequestCallBackUDP(ID, CKernel.Preferences.GetUInt("ID"), CKernel.Preferences.GetUShort("TCPPort"), buffer);
			m_SendPacketUDP(buffer);
		}

		public void ProcessSources(MemoryStream packet)
		{
			new CServerProcessSources(packet, m_IP, m_Port);
		}

		public void SendTCPSearch(MemoryStream packet, CSearcher searcher)
		{
			m_LastSearcher = searcher;
			if (m_ServerConnection != null)
			{
				m_ServerConnection.SendPacket(packet);
			}
		}

		public void SendUDPSearch(MemoryStream packet, CSearcher searcher)
		{
			m_LastSearcher = searcher;
			m_SendPacketUDP(packet);
		}

		public void RequestUDPPing()
		{
			MemoryStream buffer = new MemoryStream();
			CServerRequestPingUDP cServerRequestPingUDP = new CServerRequestPingUDP(buffer);
			m_PingTime = DateTime.Now;
			m_nFails++;
			m_RndPingValue = cServerRequestPingUDP.rndvalping;
			m_SendPacketUDP(buffer);
		}

		public void RequestUDPDescription()
		{
			MemoryStream buffer = new MemoryStream();
			new CServerRequestStatusUDP(buffer);
			m_SendPacketUDP(buffer);
		}

		public void ProcessPingUDP(MemoryStream buffer)
		{
			CServerPingResponseUDP cServerPingResponseUDP = new CServerPingResponseUDP(buffer);
			if (m_RndPingValue == cServerPingResponseUDP.rndretval)
			{
				m_LastPingTime = (uint)(DateTime.Now - m_PingTime).TotalMilliseconds;
			}
			m_nFails = 0u;
			m_Users = cServerPingResponseUDP.nUsers;
			m_Files = cServerPingResponseUDP.nfiles;
			m_MaxUsers = cServerPingResponseUDP.nMaxUsers;
			RequestUDPDescription();
		}

		public void ProcessDescriptionUDP(MemoryStream buffer)
		{
			m_nFails = 0u;
			CServerResponseStatusUDP cServerResponseStatusUDP = new CServerResponseStatusUDP(buffer);
			m_Name = cServerResponseStatusUDP.name;
			m_Description = cServerResponseStatusUDP.description;
		}

		public void ProcessSearchResults(byte[] packet)
		{
			new CServerSearchResults(new MemoryStream(packet), m_LastSearcher, esUDP: false);
		}

		public void QueryMoreResults()
		{
			MemoryStream buffer = new MemoryStream();
			new CServerQueryMoreResults(buffer);
			if (m_ServerConnection != null)
			{
				m_ServerConnection.SendPacket(buffer);
			}
		}

		public void ProcessSearchResultsUDP(MemoryStream packet)
		{
			m_nFails = 0u;
			new CServerSearchResults(packet, m_LastSearcher, esUDP: true);
		}

		private void m_SendPacketUDP(MemoryStream buffer)
		{
			if (m_EPRemote.Port > 0 && m_EPRemote.Port < 65535 && BitConverter.ToUInt32(m_EPRemote.Address.GetAddressBytes(), 0) > 16777216)
			{
				buffer.Capacity = (int)buffer.Length;
				CKernel.UDPListener.SendPacketUDP(buffer.GetBuffer(), m_EPUDPRemote);
			}
		}

		public void Save(BinaryWriter writer)
		{
			uint num = 7u;
			if (m_Name.Length > 0)
			{
				num++;
			}
			if (m_DynamicIP.Length > 0)
			{
				num++;
			}
			if (m_Description.Length > 0)
			{
				num++;
			}
			writer.Write(num);
			if (m_Name.Length > 0)
			{
				new ParameterWriter(1, m_Name, writer);
			}
			if (m_DynamicIP.Length > 0)
			{
				new ParameterWriter(133, m_DynamicIP, writer);
			}
			if (m_Description.Length > 0)
			{
				new ParameterWriter(11, m_Description, writer);
			}
			new ParameterWriter(13, m_nFails, writer);
			new ParameterWriter(14, (uint)m_Preference, writer);
			new ParameterWriter("users", m_Users, writer);
			new ParameterWriter("files", m_Files, writer);
			new ParameterWriter(12, m_LastPingTime, writer);
			new ParameterWriter(134, m_LastPingTime, writer);
			new ParameterWriter(135, m_MaxUsers, writer);
		}

		public void Load(BinaryReader reader)
		{
			uint num = reader.ReadUInt32();
			for (uint num2 = 0u; num2 != num; num2++)
			{
				CParameterReader cParameterReader = new CParameterReader(reader);
				switch ((Protocol.ServerTag)cParameterReader.id)
				{
				case Protocol.ServerTag.Name:
					m_Name = cParameterReader.valorString;
					continue;
				case Protocol.ServerTag.Description:
					m_Description = cParameterReader.valorString;
					continue;
				case Protocol.ServerTag.Preference:
					m_Preference = (Constants.ServerPriority)cParameterReader.valorNum;
					continue;
				case Protocol.ServerTag.Ping:
					m_LastPingTime = cParameterReader.valorNum;
					continue;
				case Protocol.ServerTag.DynIP:
					m_DynamicIP = cParameterReader.valorString;
					continue;
				case Protocol.ServerTag.Fails:
					m_nFails = cParameterReader.valorNum;
					continue;
				case Protocol.ServerTag.MaxUsers:
					m_MaxUsers = cParameterReader.valorNum;
					continue;
				}
				if (cParameterReader.nombreParam != null)
				{
					if (cParameterReader.nombreParam.Equals("users"))
					{
						m_Users = cParameterReader.valorNum;
					}
					else if (cParameterReader.nombreParam.Equals("files"))
					{
						m_Files = cParameterReader.valorNum;
					}
				}
			}
		}
	}
	internal class CedonkeyServerConexion : CConnection
	{
		private CServer m_Server;

		public CedonkeyServerConexion(CServer in_server)
			: base(in_server.IP, in_server.Port, null)
		{
			m_Server = in_server;
		}

		protected override void OnConnected(IAsyncResult ar)
		{
			base.OnConnected(ar);
			if (m_socket.Connected)
			{
				m_Server.LastConnection = DateTime.Now.Ticks;
				m_Server.ResetFails();
				m_Server.Connected = true;
				m_Server.SendHello();
			}
		}

		public override void OnTimeOut()
		{
		}

		protected override void OnConnectionFail(byte reason)
		{
			if (m_Server != null)
			{
				m_Server.Connected = false;
				if (!m_Server.DisconectedByUser)
				{
					switch ((Protocol.ConnectionReason)reason)
					{
					case Protocol.ConnectionReason.CannotConnect:
						m_Server.IncFails(1);
						break;
					case Protocol.ConnectionReason.ClosedConnection:
						m_Server.IncFails(2);
						break;
					case Protocol.ConnectionReason.NullPacket:
						m_Server.IncFails(3);
						break;
					case Protocol.ConnectionReason.NullID:
						m_Server.IncFails(4);
						break;
					case Protocol.ConnectionReason.InvalidHeader:
						m_Server.IncFails(5);
						break;
					}
				}
				else
				{
					string arg = "";
					switch ((Protocol.ConnectionReason)reason)
					{
					case Protocol.ConnectionReason.CannotConnect:
						arg = CKernel.Globalization["SRV_DOWN"];
						break;
					case Protocol.ConnectionReason.ClosedConnection:
						arg = CKernel.Globalization["SRV_DISCONNECTED"];
						break;
					case Protocol.ConnectionReason.NullPacket:
						arg = CKernel.Globalization["SRV_FULL"];
						break;
					case Protocol.ConnectionReason.NullID:
						arg = CKernel.Globalization["SRV_FULL"];
						break;
					case Protocol.ConnectionReason.InvalidHeader:
						arg = CKernel.Globalization["SRV_FULL"];
						break;
					}
					CLog.Log(Constants.Log.Info, "SRV_NOTCONNECT", m_Server.Name, arg);
				}
				if (m_Server != null)
				{
					m_Server.DisconectedByUser = false;
				}
				if (m_Server != null && m_Server.LastSearch != null)
				{
					m_Server.LastSearch.OnTCPSearchEnded();
				}
			}
			CloseConnection();
			m_Server = null;
		}

		protected override void ProcessDonkeyPacket(ref byte[] packet)
		{
			if (m_Server == null)
			{
				return;
			}
			try
			{
				switch ((Protocol.ServerCommand)m_DonkeyHeader.Command)
				{
				case Protocol.ServerCommand.ServerMessage:
					m_Server.SetMessage(packet);
					break;
				case Protocol.ServerCommand.IDChange:
				{
					string arg = "low ID";
					bool isHighID = false;
					BinaryReader binaryReader = new BinaryReader(new MemoryStream(packet));
					uint num = binaryReader.ReadUInt32();
					if (binaryReader.PeekChar() > 0)
					{
						m_Server.TCPFlags = binaryReader.ReadUInt32();
						if (binaryReader.PeekChar() > 0)
						{
							m_Server.MainPort = (ushort)binaryReader.ReadUInt32();
						}
					}
					else
					{
						m_Server.TCPFlags = 0u;
					}
					if (num != 0)
					{
						if (m_Server.ConnectionReady())
						{
							if (num > 16777216)
							{
								arg = "high ID";
								isHighID = true;
								CKernel.ServersList.LowIDRetryHelper.GotHighID();
							}
							else if (CKernel.ServersList.LowIDRetryHelper.ShouldRetry())
							{
								CLog.Log(Constants.Log.Info, CKernel.Globalization["LOW_ID_RETRY"], m_Server.Description);
								CKernel.ServersList.ActiveServer = null;
								CloseConnection();
								break;
							}
							CLog.Log(Constants.Log.Notify, "SRV_NEW_ID", arg, num);
							CKernel.ServersList.ActiveServer.IsHighID = isHighID;
							CKernel.ServersList.ActiveServer.UserID = num;
							CKernel.Preferences.SetProperty("ID", num);
						}
					}
					else
					{
						OnConnectionFail(4);
					}
					break;
				}
				case Protocol.ServerCommand.SearchResult:
					m_Server.ProcessSearchResults(packet);
					break;
				case Protocol.ServerCommand.FoundSources:
					m_Server.ProcessSources(new MemoryStream(packet));
					break;
				case Protocol.ServerCommand.ServerState:
					m_Server.UpdateState(packet);
					break;
				case Protocol.ServerCommand.ServerIdent:
					m_Server.ProcessDescription(packet);
					break;
				case Protocol.ServerCommand.ServerList:
					m_Server.ProcessServerList(packet);
					break;
				case Protocol.ServerCommand.CallBackRequested:
					m_Server.ProcessCallBackResponse(packet);
					break;
				}
			}
			catch (Exception)
			{
				CLog.Log(Constants.Log.Verbose, "SRV_PAQ_TCP_ERROR", m_DonkeyHeader.Command);
			}
		}

		protected override void ProcessMulePacket(ref byte[] packet)
		{
			ProcessDonkeyPacket(ref packet);
		}
	}
	internal class CServersList : CollectionBase
	{
		public class ServerListSorter : IComparer
		{
			int IComparer.Compare(object x, object y)
			{
				if (x == null || y == null)
				{
					return 0;
				}
				CServer cServer = (CServer)x;
				CServer cServer2 = (CServer)y;
				byte b = (byte)(cServer.Priority + 1);
				byte b2 = (byte)(cServer2.Priority + 1);
				if (b == 2)
				{
					b = 0;
				}
				if (b2 == 2)
				{
					b2 = 0;
				}
				if (b < b2)
				{
					return -1;
				}
				if (b > b2)
				{
					return 1;
				}
				if (cServer.Files > cServer2.Files)
				{
					return -1;
				}
				return 1;
			}
		}

		private int m_ConnectionIndex;

		private int m_FailedConnetions;

		private DateTime m_LastUDPSourceSearch;

		private DateTime m_LastPingUDP;

		private int m_UDPSourceSearchFileIndex;

		private int m_SourceSearchServerIndex;

		private int m_ServerPingUDPIndex;

		private CServer m_ActiveServer;

		private int m_TCPSourceSearchFileIndex;

		private DateTime m_NextTCPSourcesSearch;

		private CLowIDRetryHelper m_lowIDRetryHelper;

		private int m_TimesshownUDPClosedMessage;

		public CServer ActiveServer
		{
			get
			{
				return m_ActiveServer;
			}
			set
			{
				m_ActiveServer = value;
			}
		}

		public DateTime NextTCPSourcesSearch
		{
			set
			{
				m_NextTCPSourcesSearch = value;
			}
		}

		public CLowIDRetryHelper LowIDRetryHelper => m_lowIDRetryHelper;

		public CServer this[int index]
		{
			get
			{
				return (CServer)base.InnerList[index];
			}
			set
			{
				base.InnerList[index] = value;
			}
		}

		public CServer this[uint ip, ushort port]
		{
			get
			{
				lock (this)
				{
					IEnumerator enumerator = GetEnumerator();
					try
					{
						while (enumerator.MoveNext())
						{
							CServer cServer = (CServer)enumerator.Current;
							if (cServer.IP == ip && (port == 0 || cServer.Port == port))
							{
								return cServer;
							}
						}
					}
					finally
					{
						IDisposable disposable = enumerator as IDisposable;
						if (disposable != null)
						{
							disposable.Dispose();
						}
					}
				}
				return null;
			}
		}

		public CServersList()
		{
			m_ConnectionIndex = 0;
			m_ActiveServer = null;
			m_LastUDPSourceSearch = DateTime.MinValue;
			m_LastPingUDP = DateTime.MinValue;
			m_NextTCPSourcesSearch = DateTime.MaxValue;
			m_UDPSourceSearchFileIndex = 0;
			m_TCPSourceSearchFileIndex = 0;
			m_SourceSearchServerIndex = 0;
			m_ServerPingUDPIndex = 0;
			m_TimesshownUDPClosedMessage = 0;
			m_lowIDRetryHelper = new CLowIDRetryHelper();
		}

		~CServersList()
		{
			if (m_ActiveServer != null)
			{
				m_ActiveServer.Disconnect();
			}
		}

		private bool m_ConnectToNextServers()
		{
			if (base.Count == 0)
			{
				return true;
			}
			if (m_ActiveServer != null)
			{
				m_DeleteFailedServers();
				return true;
			}
			if (m_FailedConnetions <= 0)
			{
				m_FailedConnetions = 3;
			}
			if (m_ConnectionIndex >= base.Count)
			{
				lock (base.InnerList.SyncRoot)
				{
					foreach (CServer inner in base.InnerList)
					{
						inner.ResetFails();
					}
				}
				m_ConnectionIndex = 0;
				if (ActiveServer != null)
				{
					return true;
				}
				return false;
			}
			while (m_FailedConnetions > 0 && m_ConnectionIndex < base.Count)
			{
				CServer cServer2 = this[m_ConnectionIndex];
				m_ConnectionIndex++;
				m_FailedConnetions--;
				cServer2.Connect();
			}
			return true;
		}

		private void m_DeleteFailedServers()
		{
			int num = 0;
			for (int i = 0; i != base.Count; i++)
			{
				CServer cServer = this[i];
				if (cServer.Fails >= CKernel.Preferences.GetShort("MaxServerFails") && cServer != ActiveServer)
				{
					RemoveAt(i);
					CKernel.DeleteServer(cServer.IP, cServer.Port);
					num++;
				}
			}
			CLog.Log(Constants.Log.Info, "SRV_DELETED", num);
		}

		public int Add(CServer value)
		{
			return base.InnerList.Add(value);
		}

		public CServer Add(uint ip, ushort port)
		{
			if (ip < 16777216 || port == 0 || port >= 65531)
			{
				return null;
			}
			if (this[ip, 0] == null)
			{
				CServer cServer = new CServer(ip, port);
				Add(cServer);
				CKernel.NewServer(cServer);
				return cServer;
			}
			return null;
		}

		public CServer Add(string strIP, ushort port)
		{
			IPAddress iPAddress = IPAddress.Parse(strIP);
			uint ip = BitConverter.ToUInt32(iPAddress.GetAddressBytes(), 0);
			return Add(ip, port);
		}

		public int IndexOf(CServer value)
		{
			return base.InnerList.IndexOf(value);
		}

		public void Insert(int index, CServer value)
		{
			base.InnerList.Insert(index, value);
		}

		public void Remove(CServer value)
		{
			base.InnerList.Remove(value);
		}

		public bool Remove(uint ip, ushort port)
		{
			CServer cServer = this[ip, port];
			if (cServer != null)
			{
				base.InnerList.Remove(cServer);
				CKernel.DeleteServer(ip, port);
				return true;
			}
			return false;
		}

		public new void Clear()
		{
			if (m_ActiveServer != null)
			{
				m_ActiveServer.Disconnect();
				m_ActiveServer = null;
			}
			base.InnerList.Clear();
		}

		public bool Contains(CServer value)
		{
			return base.InnerList.Contains(value);
		}

		public void ConnectToAnyServer()
		{
			m_FailedConnetions = 0;
			if (m_ConnectionIndex >= base.Count)
			{
				m_ConnectionIndex = 0;
			}
			if (ActiveServer != null)
			{
				ActiveServer.Disconnect();
				ActiveServer = null;
			}
			else
			{
				m_ConnectToNextServers();
			}
		}

		public bool ConnectToServer(uint ip, ushort port)
		{
			CServer cServer = this[ip, port];
			if (cServer != null)
			{
				if (m_ActiveServer != null)
				{
					m_ActiveServer.Disconnect();
					m_ActiveServer = null;
				}
				cServer.DisconectedByUser = true;
				cServer.Connect();
				return true;
			}
			return false;
		}

		public bool IsTheActiveServer(uint IP, ushort port)
		{
			if (ActiveServer != null && ActiveServer.IP == IP && ActiveServer.Port == port)
			{
				return true;
			}
			return false;
		}

		public void SetServerPriority(uint ip, ushort port, Constants.ServerPriority priority)
		{
			lock (this)
			{
				foreach (CServer inner in base.InnerList)
				{
					if (inner.IP == ip && (port == 0 || inner.Port == port))
					{
						inner.Priority = priority;
						break;
					}
				}
			}
		}

		public bool ConnectionFailed(CServer server, byte reason)
		{
			bool flag = false;
			bool result = true;
			lock (this)
			{
				if (server == ActiveServer)
				{
					ActiveServer = null;
					m_FailedConnetions = 0;
					m_ConnectionIndex = 0;
					CLog.Log(Constants.Log.Info, "SRV_CNN_LOST");
					if (!CKernel.Preferences.GetBool("AutoReconnect"))
					{
						return false;
					}
					flag = true;
					result = false;
				}
				else if (ActiveServer != null)
				{
					return false;
				}
				if (m_ConnectionIndex > 0)
				{
					m_FailedConnetions++;
					flag = true;
				}
			}
			if (flag)
			{
				while (!m_ConnectToNextServers())
				{
					Thread.Sleep(300000);
				}
			}
			return result;
		}

		public void RequestCallBackUDP(uint ServerIP, ushort ServerPort, uint IDClient)
		{
			CServer cServer = this[ServerIP, ServerPort];
			if (cServer == null)
			{
				cServer = Add(ServerIP, ServerPort);
			}
			cServer?.RequestCallBackUDP(IDClient);
		}

		public void SearchNextSourcesTCP()
		{
			if (ActiveServer != null && !ActiveServer.AllFilesPublished && DateTime.Now - ActiveServer.LastPublishedTime > new TimeSpan(0, 1, 0))
			{
				ActiveServer.PublishSharedFiles();
			}
			if (m_NextTCPSourcesSearch > DateTime.Now || ActiveServer == null || CKernel.FilesList.Count == 0)
			{
				return;
			}
			if (m_TimesshownUDPClosedMessage < 8)
			{
				m_TimesshownUDPClosedMessage++;
			}
			if (!CKernel.UDPListener.PortIsAccesible && m_TimesshownUDPClosedMessage < 8 && m_TimesshownUDPClosedMessage > 2 && CKernel.Preferences.GetUInt("ID") > 16777216)
			{
				if (m_TimesshownUDPClosedMessage < 7)
				{
					CLog.Log(Constants.Log.Info, "UDP_PORT_NOT_OPEN");
				}
				else
				{
					CLog.Log(Constants.Log.Notify, "UDP_PORT_NOT_OPEN");
				}
			}
			ArrayList arrayList = new ArrayList();
			do
			{
				if (CKernel.FilesList.Count <= m_TCPSourceSearchFileIndex)
				{
					m_TCPSourceSearchFileIndex = 0;
					break;
				}
				CElement cElement = CKernel.FilesList[m_TCPSourceSearchFileIndex];
				m_TCPSourceSearchFileIndex++;
				if (cElement.SourcesList != null && cElement.File.FileStatus != Protocol.FileState.Stopped && cElement.File.MaxSources > cElement.SourcesList.Count() - 5)
				{
					arrayList.Add(cElement.File.FileHash);
				}
			}
			while (arrayList.Count < 15);
			if (m_TCPSourceSearchFileIndex == 0 || arrayList.Count == 0)
			{
				m_NextTCPSourcesSearch = DateTime.Now + new TimeSpan(0, 13, 0);
			}
			else
			{
				m_NextTCPSourcesSearch = DateTime.Now + new TimeSpan(0, 0, 20 * arrayList.Count);
			}
			if (arrayList.Count > 0)
			{
				ActiveServer.RequestSources(arrayList);
			}
		}

		public void SearchNextSourcesUDP()
		{
			if (base.Count <= 0 || CKernel.FilesList.Count <= 0 || DateTime.Now.Ticks - m_LastUDPSourceSearch.Ticks <= 3000000000u)
			{
				return;
			}
			m_LastUDPSourceSearch = DateTime.Now;
			if (base.Count <= m_SourceSearchServerIndex)
			{
				m_SourceSearchServerIndex = 0;
			}
			CServer cServer = this[m_SourceSearchServerIndex];
			ArrayList arrayList = new ArrayList();
			uint num = 0u;
			do
			{
				m_UDPSourceSearchFileIndex++;
				if (CKernel.FilesList.Count <= m_UDPSourceSearchFileIndex)
				{
					m_UDPSourceSearchFileIndex = 0;
				}
				CElement cElement = CKernel.FilesList[m_UDPSourceSearchFileIndex];
				if (cElement.SourcesList != null && cElement.File.FileStatus != Protocol.FileState.Stopped && cElement.File.MaxSources > cElement.SourcesList.Count() - 5)
				{
					arrayList.Add(cElement.File.FileHash);
					if (arrayList.Count >= 35)
					{
						break;
					}
				}
				num++;
			}
			while (num < CKernel.FilesList.Count);
			cServer.RequestSourcesUDP(arrayList);
			m_SourceSearchServerIndex++;
		}

		public void NextPingUDP()
		{
			if (base.Count > 0 && DateTime.Now - m_LastPingUDP > new TimeSpan(0, 240, 0))
			{
				m_LastPingUDP = DateTime.Now;
				if (base.Count <= m_ServerPingUDPIndex)
				{
					m_ServerPingUDPIndex = 0;
				}
				CServer cServer = this[m_ServerPingUDPIndex];
				m_ServerPingUDPIndex++;
				cServer.RequestUDPPing();
			}
		}

		public void Sort()
		{
			IComparer comparer = new ServerListSorter();
			base.InnerList.Sort(comparer);
		}

		public int Load(string fullpathfile, bool clear)
		{
			if (clear)
			{
				Clear();
			}
			if (fullpathfile.Length == 0)
			{
				fullpathfile = Path.Combine(CKernel.DllDirectory, "server.met");
			}
			FileStream fileStream;
			try
			{
				fileStream = File.OpenRead(fullpathfile);
			}
			catch
			{
				return 0;
			}
			BinaryReader binaryReader = new BinaryReader(fileStream);
			int num = 0;
			try
			{
				byte b = binaryReader.ReadByte();
				if (!Enum.IsDefined(typeof(Protocol.ServerMet), b))
				{
					fileStream.Close();
					CLog.Log(Constants.Log.Notify, "SRVMET_INVALID");
					return 0;
				}
				for (uint num2 = binaryReader.ReadUInt32(); num2 != 0; num2--)
				{
					uint ip = binaryReader.ReadUInt32();
					ushort port = binaryReader.ReadUInt16();
					CServer cServer = Add(ip, port);
					if (cServer != null)
					{
						num++;
					}
					else
					{
						cServer = this[ip, 0];
					}
					cServer.Load(binaryReader);
				}
				Sort();
			}
			catch (EndOfStreamException)
			{
			}
			catch (Exception)
			{
				CLog.Log(Constants.Log.Notify, "SRVMET_INVALID");
			}
			fileStream.Close();
			CLog.Log(Constants.Log.Info, "SRV_ADDED", num);
			return num;
		}

		public void Save(string fullpathfile)
		{
			int count = base.Count;
			if (count == 0)
			{
				return;
			}
			if (fullpathfile.Length == 0)
			{
				fullpathfile = Path.Combine(CKernel.DllDirectory, "server.met");
			}
			FileStream fileStream;
			try
			{
				fileStream = File.OpenWrite(fullpathfile);
			}
			catch
			{
				return;
			}
			try
			{
				BinaryWriter binaryWriter = new BinaryWriter(fileStream);
				byte value = 224;
				binaryWriter.Write(value);
				binaryWriter.Write(count);
				for (int i = 0; i != count; i++)
				{
					if (this[i].Fails < CKernel.Preferences.GetShort("MaxServerFails"))
					{
						binaryWriter.Write(this[i].IP);
						binaryWriter.Write(this[i].Port);
						this[i].Save(binaryWriter);
					}
				}
				binaryWriter.Close();
				fileStream.Close();
			}
			catch (Exception)
			{
			}
		}
	}
	internal class CLowIDRetryHelper
	{
		private byte m_numRetriesLowID;

		private ushort m_tcpPort;

		private ushort m_udpPort;

		public CLowIDRetryHelper()
		{
			uint uInt = CKernel.Preferences.GetUInt("ID");
			if (uInt > 16777216)
			{
				m_numRetriesLowID = 3;
				m_tcpPort = (ushort)CKernel.Preferences.GetProperty("TCPPort");
				m_udpPort = (ushort)CKernel.Preferences.GetProperty("UDPPort");
			}
			else
			{
				m_numRetriesLowID = 0;
				m_tcpPort = 0;
				m_tcpPort = 0;
			}
		}

		public bool ShouldRetry()
		{
			bool result = false;
			if (m_numRetriesLowID > 0)
			{
				lock (this)
				{
					if (m_tcpPort != (ushort)CKernel.Preferences.GetProperty("TCPPort") || m_udpPort != (ushort)CKernel.Preferences.GetProperty("UDPPort"))
					{
						m_numRetriesLowID = 0;
						result = false;
					}
					else
					{
						m_numRetriesLowID--;
						result = true;
					}
				}
			}
			return result;
		}

		public void GotHighID()
		{
			lock (this)
			{
				m_numRetriesLowID = 3;
				m_tcpPort = (ushort)CKernel.Preferences.GetProperty("TCPPort");
				m_udpPort = (ushort)CKernel.Preferences.GetProperty("UDPPort");
			}
		}
	}
	internal class CSourcesList
	{
		private ArrayList m_ArrayList;

		private CElement m_Element;

		private ushort[] m_Avaibility;

		private DateTime m_LastTCPSearch;

		private DateTime m_LastSourceExchangeRequest;

		private float m_DownloadSpeed;

		private float m_PrevDownloadSpeed;

		private ushort m_nUsableClients;

		private ushort m_nDownloadingClients;

		private DateTime m_LastCrumbsetRequest;

		public DateTime LastCrumbsetRequest
		{
			get
			{
				return m_LastCrumbsetRequest;
			}
			set
			{
				m_LastCrumbsetRequest = value;
			}
		}

		public DateTime GetLastSourceExchangeRequest()
		{
			return m_LastSourceExchangeRequest;
		}

		public void SetLastSourceExchangeRequest()
		{
			m_LastSourceExchangeRequest = DateTime.Now;
		}

		public float GetDownloadSpeed()
		{
			return (float)Math.Round(m_DownloadSpeed / 1024f, 1);
		}

		public ushort GetDownloadingClients()
		{
			return m_nDownloadingClients;
		}

		public ushort GetUsableClients()
		{
			return m_nUsableClients;
		}

		public ushort[] GetChunksAvaibility()
		{
			return m_Avaibility;
		}

		public CSourcesList(CElement in_Element)
		{
			m_ArrayList = ArrayList.Synchronized(new ArrayList());
			m_Element = in_Element;
			m_Avaibility = null;
			new Random();
			m_LastTCPSearch = DateTime.MinValue;
			m_LastSourceExchangeRequest = DateTime.MinValue;
			m_DownloadSpeed = 0f;
			m_LastCrumbsetRequest = DateTime.MinValue;
		}

		public int Count()
		{
			return m_ArrayList.Count;
		}

		public IEnumerator GetEnumerator()
		{
			return m_ArrayList.GetEnumerator();
		}

		public virtual object SyncRoot()
		{
			return m_ArrayList.SyncRoot;
		}

		public object Item(int index)
		{
			return m_ArrayList[index];
		}

		public CClient GetSource(uint ID, ushort port, uint serverIP, byte[] ClientHash)
		{
			return CKernel.GetClient(m_ArrayList, ID, port, serverIP, ClientHash);
		}

		public bool RemoveNoNeededSource()
		{
			CClient cClient = null;
			CClient cClient2 = null;
			lock (m_ArrayList.SyncRoot)
			{
				foreach (CClient array in m_ArrayList)
				{
					if (array.DownloadState == Protocol.DownloadState.NoNeededParts)
					{
						cClient = array;
						break;
					}
					if (array.DownloadState == Protocol.DownloadState.OnQueue && (array.connection == null || !array.connection.Connected) && array.QRDownload == 0)
					{
						cClient2 = array;
					}
				}
			}
			if (cClient != null)
			{
				RemoveSource(cClient);
				return true;
			}
			if (cClient2 != null)
			{
				RemoveSource(cClient2);
				return true;
			}
			return false;
		}

		public bool AddSource(CClient source, bool ignoreMax)
		{
			bool flag = (m_Element != null && m_ArrayList.Count < m_Element.File.MaxSources) || RemoveNoNeededSource() || source.SoftwareID == 54;
			if (ignoreMax)
			{
				flag = true;
			}
			if (flag && !m_ArrayList.Contains(source) && (source.UserID != CKernel.Preferences.GetUInt("ID") || source.Port != CKernel.Preferences.GetUShort("TCPPort")))
			{
				CClient client = CKernel.GetClient(m_ArrayList, source.UserID, source.Port, source.ServerIP, source.UserHash);
				if (client != null)
				{
					source = client;
					return false;
				}
				m_ArrayList.Add(source);
				CKernel.NewSource(source, CKernel.HashToString(source.DownFileHash));
				return true;
			}
			CKernel.ClientsList.IsClientNeeded(source);
			return false;
		}

		public bool OtherClientsSameProxyInterestedOn(int chunk)
		{
			try
			{
				lock (m_ArrayList.SyncRoot)
				{
					foreach (CClient array in m_ArrayList)
					{
						if (array.DownFileChunks != null && array.DownFileChunks.Length >= chunk && array.DownFileChunks[chunk] == 0 && array.WebCacheName == CKernel.WebCache.Name)
						{
							return true;
						}
					}
				}
			}
			catch
			{
			}
			return false;
		}

		public void UpdateChunksAvaibility()
		{
			if (m_Avaibility == null)
			{
				m_Avaibility = new ushort[CHash.GetChunksCount(m_Element.File.FileSize)];
			}
			ushort[] array = new ushort[m_Avaibility.Length];
			if (m_Element == null)
			{
				return;
			}
			int numChunks = m_Element.File.NumChunks;
			for (int i = 0; i != array.Length; i++)
			{
				array[i] = 0;
			}
			lock (m_ArrayList.SyncRoot)
			{
				foreach (CClient array4 in m_ArrayList)
				{
					if (m_Element == null)
					{
						return;
					}
					byte[] downFileChunks = array4.DownFileChunks;
					if (downFileChunks == null)
					{
						continue;
					}
					for (int j = 0; j != numChunks; j++)
					{
						if (downFileChunks[j] == 3)
						{
							ushort[] array3;
							ushort[] array2 = (array3 = array);
							int num = j;
							nint num2 = num;
							array2[num] = (ushort)(array3[num2] + 1);
						}
					}
				}
			}
			m_Avaibility = array;
		}

		public void AddChunksAvaibility(byte[] chunkStatus)
		{
			if (m_Avaibility == null)
			{
				m_Avaibility = new ushort[CHash.GetChunksCount(m_Element.File.FileSize)];
			}
			if (chunkStatus == null || chunkStatus.Length != m_Avaibility.Length)
			{
				return;
			}
			for (int i = 0; i != chunkStatus.Length; i++)
			{
				if (chunkStatus[i] == 3)
				{
					ushort[] avaibility;
					ushort[] array = (avaibility = m_Avaibility);
					int num = i;
					nint num2 = num;
					array[num] = (ushort)(avaibility[num2] + 1);
				}
			}
		}

		public void RemoveChunksAvaibility(byte[] chunkStatus)
		{
			if (m_Element == null)
			{
				return;
			}
			if (m_Avaibility == null)
			{
				m_Avaibility = new ushort[CHash.GetChunksCount(m_Element.File.FileSize)];
			}
			if (chunkStatus == null || chunkStatus.Length != m_Avaibility.Length)
			{
				return;
			}
			for (int i = 0; i != chunkStatus.Length; i++)
			{
				if (chunkStatus[i] == 3 && m_Avaibility[i] > 0)
				{
					ushort[] avaibility;
					ushort[] array = (avaibility = m_Avaibility);
					int num = i;
					nint num2 = num;
					array[num] = (ushort)(avaibility[num2] - 1);
				}
			}
		}

		public int SelectChunk(byte[] clientPartStatus, int lastRequestedPart)
		{
			ArrayList arrayList = new ArrayList();
			ArrayList arrayList2 = new ArrayList();
			ArrayList arrayList3 = new ArrayList();
			ArrayList arrayList4 = new ArrayList();
			ArrayList arrayList5 = new ArrayList();
			ArrayList arrayList6 = new ArrayList();
			uint num = 10u;
			uint num2 = 1u;
			if (m_Element == null)
			{
				return -1;
			}
			if (lastRequestedPart > -1 && m_Element.File.RemainingToAskInChunk(lastRequestedPart))
			{
				return lastRequestedPart;
			}
			if (m_Avaibility.Length == 1)
			{
				return 0;
			}
			byte[] chunksStatus = m_Element.File.ChunksStatus;
			if ((clientPartStatus == null || clientPartStatus[0] == 3) && m_Element.File.IsEmptyChunk(0))
			{
				CLog.Log(Constants.Log.Verbose, "selected 1st chunk");
				return 0;
			}
			for (int i = 0; i != m_Avaibility.Length; i++)
			{
				if ((clientPartStatus == null || clientPartStatus[i] == 3) && m_Element.File.RemainingToAskInChunk(i))
				{
					if (m_Avaibility[i] < num)
					{
						num = m_Avaibility[i];
					}
					if (m_Avaibility[i] > num2)
					{
						num2 = m_Avaibility[i];
					}
				}
			}
			for (int j = 0; j != m_Avaibility.Length; j++)
			{
				if ((chunksStatus[j] != 1 && chunksStatus[j] != 0) || (clientPartStatus != null && clientPartStatus[j] != 3))
				{
					continue;
				}
				if (m_Avaibility[j] == num && num < num2)
				{
					if (m_Element.File.RequestingBlocksInChunk(j))
					{
						arrayList.Add(j);
					}
					else if (!m_Element.File.IsEmptyChunk(j))
					{
						arrayList2.Add(j);
					}
					else
					{
						arrayList3.Add(j);
					}
				}
				else if (m_Element.File.RequestingBlocksInChunk(j))
				{
					arrayList6.Add(j);
				}
				else if (m_Element.File.IsEmptyChunk(j))
				{
					arrayList5.Add(j);
				}
				else
				{
					arrayList4.Add(j);
				}
			}
			Random random = new Random();
			int num3;
			do
			{
				if (arrayList.Count > 0)
				{
					num3 = (int)arrayList[random.Next(arrayList.Count - 1)];
					arrayList.Remove(num3);
					continue;
				}
				if (arrayList3.Count > 0)
				{
					num3 = (int)arrayList3[random.Next(arrayList3.Count - 1)];
					arrayList3.Remove(num3);
					continue;
				}
				if (arrayList4.Count > 0)
				{
					num3 = (int)arrayList4[random.Next(arrayList4.Count - 1)];
					arrayList4.Remove(num3);
					continue;
				}
				if (arrayList5.Count > 0)
				{
					num3 = (int)arrayList5[random.Next(arrayList5.Count - 1)];
					arrayList5.Remove(num3);
					continue;
				}
				if (arrayList6.Count > 0)
				{
					num3 = (int)arrayList6[random.Next(arrayList6.Count - 1)];
					arrayList6.Remove(num3);
					continue;
				}
				num3 = -1;
				break;
			}
			while (!m_Element.File.RemainingToAskInChunk(num3));
			return num3;
		}

		public void RemoveSource(CClient Client)
		{
			if (m_ArrayList.Contains(Client))
			{
				RemoveChunksAvaibility(Client.DownFileChunks);
				m_ArrayList.Remove(Client);
				Client.RemoveDownload();
				Client.SwapToOtherFile();
			}
			CKernel.ClientsList.IsClientNeeded(Client);
		}

		public bool Contains(CClient client)
		{
			return m_ArrayList.Contains(client);
		}

		public void Pause()
		{
		}

		public void Clean()
		{
			m_Element = null;
			while (m_ArrayList.Count > 0)
			{
				CClient client = (CClient)m_ArrayList[0];
				RemoveSource(client);
			}
		}

		public void Process()
		{
			float num = 0f;
			ushort num2 = 0;
			ushort num3 = 0;
			ArrayList arrayList = null;
			lock (m_ArrayList.SyncRoot)
			{
				try
				{
					foreach (CClient array in m_ArrayList)
					{
						float num4 = 1f;
						if (array.DownloadState == Protocol.DownloadState.NoNeededParts)
						{
							num4 = 2f;
						}
						else if (array.SoftwareID == 10 && array.DownloadTries > 0)
						{
							num4 = 0.55f;
						}
						else if (array.QRDownload == 0 && array.DownloadTries > 0 && array.UserID > 16777216)
						{
							num4 = 0.75f;
						}
						if (DateTime.Now - array.LastDownloadRequest > new TimeSpan(0, 0, (int)(21f * num4) - 1, 0) && array.DownloadState != Protocol.DownloadState.Connecting && array.DownloadState != Protocol.DownloadState.Downloading && array.DownloadState != Protocol.DownloadState.Connected && array.DownloadState != Protocol.DownloadState.WaitCallBack)
						{
							if (!array.AskingUDP)
							{
								array.TryUDPDownload();
							}
							else if (DateTime.Now - array.LastDownloadRequest > new TimeSpan(0, 0, (int)(21f * num4), 0))
							{
								array.TryDownload();
							}
						}
						if (array.DownloadState == Protocol.DownloadState.Downloading)
						{
							num2++;
							array.UpdateDownloadSpeed();
							num += array.DownloadSpeed;
						}
						if (array.DownloadState == Protocol.DownloadState.WaitCallBack && array.CallBackTimedOut)
						{
							if (arrayList == null)
							{
								arrayList = new ArrayList();
							}
							arrayList.Add(array);
						}
						if (array.DownloadState != Protocol.DownloadState.None && array.DownloadState != Protocol.DownloadState.NoNeededParts)
						{
							num3++;
						}
					}
				}
				catch (InvalidOperationException)
				{
				}
			}
			if (arrayList != null)
			{
				foreach (CClient item in arrayList)
				{
					item.OnDisconnect(1);
				}
			}
			m_PrevDownloadSpeed = m_DownloadSpeed;
			m_DownloadSpeed = num;
			m_nDownloadingClients = num2;
			m_nUsableClients = num3;
		}
	}
	internal class CSourceOld
	{
		public byte[] FileHash;

		public byte[] UserHash;

		public byte[] FileChunks;

		public DateTime DeletedTime;

		public CSourceOld(CClient client)
		{
			FileHash = client.DownFileHash;
			UserHash = client.UserHash;
			FileChunks = client.DownFileChunks;
			DeletedTime = DateTime.Now;
		}
	}
	internal class CSourcesOld
	{
		private ArrayList m_ArrayList;

		private TimeSpan m_diffTime;

		private TimeSpan m_diffCleaningTime;

		private DateTime m_LastCleaned;

		public CSourcesOld()
		{
			m_ArrayList = ArrayList.Synchronized(new ArrayList());
			ref TimeSpan diffTime = ref m_diffTime;
			diffTime = new TimeSpan(0, 50, 0);
			ref TimeSpan diffCleaningTime = ref m_diffCleaningTime;
			diffCleaningTime = new TimeSpan(0, 10, 0);
			m_LastCleaned = DateTime.MinValue;
		}

		public CSourceOld GetSourceOld(byte[] UserHash)
		{
			lock (m_ArrayList.SyncRoot)
			{
				foreach (CSourceOld array in m_ArrayList)
				{
					if (CKernel.SameHash(ref UserHash, ref array.UserHash))
					{
						return array;
					}
				}
			}
			return null;
		}

		public bool AddClient(CClient client)
		{
			if (client.DownFileChunks == null)
			{
				return false;
			}
			CSourceOld sourceOld = GetSourceOld(client.UserHash);
			if (sourceOld == null)
			{
				CSourceOld value = new CSourceOld(client);
				m_ArrayList.Add(value);
				return true;
			}
			sourceOld.DeletedTime = DateTime.Now;
			return false;
		}

		public void CleanOldSources()
		{
			if (DateTime.Now - m_LastCleaned < m_diffCleaningTime)
			{
				return;
			}
			m_LastCleaned = DateTime.Now;
			ArrayList arrayList = null;
			lock (m_ArrayList.SyncRoot)
			{
				foreach (CSourceOld array in m_ArrayList)
				{
					if (DateTime.Now - array.DeletedTime > m_diffTime)
					{
						if (arrayList == null)
						{
							arrayList = new ArrayList();
						}
						arrayList.Add(array);
					}
				}
			}
			if (arrayList == null)
			{
				return;
			}
			foreach (CSourceOld item in arrayList)
			{
				m_ArrayList.Remove(item);
			}
		}
	}
	public class CStatistics
	{
		private ulong m_SessionDown;

		private ulong m_SessionDownWebCache;

		private ulong m_SessionUp;

		private DateTime m_StartTime;

		public DateTime KernelStartedTime => m_StartTime;

		public ulong GetSesionDown()
		{
			return m_SessionDown;
		}

		public ulong GetSesionDownWebCache()
		{
			return m_SessionDownWebCache;
		}

		public ulong GetSessionUp()
		{
			return m_SessionUp;
		}

		public float GetAvgDown()
		{
			TimeSpan timeSpan = DateTime.Now - m_StartTime;
			return (float)m_SessionDown / 1024f / ((float)timeSpan.TotalSeconds + 1f);
		}

		public float GetAvgUp()
		{
			TimeSpan timeSpan = DateTime.Now - m_StartTime;
			return (float)m_SessionUp / 1024f / ((float)timeSpan.TotalSeconds + 1f);
		}

		public CStatistics()
		{
			m_StartTime = DateTime.Now;
			m_SessionDown = 0uL;
			m_SessionDown = 0uL;
			m_SessionUp = 0uL;
			m_SessionDownWebCache = 0uL;
		}

		public void IncSessionDown(int nbytes)
		{
			m_SessionDown += (ulong)nbytes;
		}

		public void IncSessionDownWebCache(int nbytes)
		{
			m_SessionDown += (ulong)nbytes;
			m_SessionDownWebCache += (ulong)nbytes;
		}

		public void IncSessionUp(int nbytes)
		{
			m_SessionUp += (ulong)nbytes;
		}
	}
	public enum CompressionType
	{
		GZip,
		Zip
	}
	public class Compresion
	{
		private static CompressionType m_CompressionProvider = CompressionType.Zip;

		private Stream m_streaminput = null;

		private Stream m_streamoutput = null;

		private byte[] m_byteinput = new byte[10];

		private byte[] m_byteoutput = new byte[10];

		public Stream SetStream
		{
			set
			{
				m_streaminput = null;
				m_streaminput = value;
				m_byteinput = null;
				m_byteinput = new byte[m_streaminput.Length];
				m_streaminput.Seek(0L, SeekOrigin.Begin);
				m_streaminput.Read(m_byteinput, 0, (int)m_streaminput.Length);
				if (m_CompressionProvider == CompressionType.GZip)
				{
					CompresNowGZip();
				}
				else if (m_CompressionProvider == CompressionType.Zip)
				{
					CompresNowZip();
				}
			}
		}

		public byte[] SetArray
		{
			set
			{
				m_byteinput = null;
				m_byteinput = new byte[value.Length];
				m_byteinput = value;
				m_streaminput = null;
				m_streaminput = new MemoryStream(value);
				if (m_CompressionProvider == CompressionType.GZip)
				{
					CompresNowGZip();
				}
				else if (m_CompressionProvider == CompressionType.Zip)
				{
					CompresNowZip();
				}
			}
		}

		public object SetObject
		{
			set
			{
				Stream stream = null;
				BinaryFormatter binaryFormatter = new BinaryFormatter();
				binaryFormatter.Serialize(stream, value);
				SetStream = stream;
			}
		}

		public Stream ToStream => m_streamoutput;

		public byte[] ToArray => m_byteoutput;

		public CompressionType CompressionProvider
		{
			get
			{
				return m_CompressionProvider;
			}
			set
			{
				if (value == CompressionType.GZip || value == CompressionType.Zip)
				{
					m_CompressionProvider = value;
				}
			}
		}

		public Compresion()
		{
		}

		public Compresion(Stream Input)
		{
			if (Input != null)
			{
				SetStream = Input;
			}
		}

		public Compresion(Stream Input, CompressionType CompressionProvider)
		{
			this.CompressionProvider = CompressionProvider;
			if (Input != null)
			{
				SetStream = Input;
			}
		}

		public Compresion(byte[] DataInput)
		{
			if (DataInput != null)
			{
				SetArray = DataInput;
			}
		}

		public Compresion(byte[] DataInput, CompressionType CompressionProvider)
		{
			this.CompressionProvider = CompressionProvider;
			if (DataInput != null)
			{
				SetArray = DataInput;
			}
		}

		public Compresion(object objeto)
		{
			if (objeto != null)
			{
				SetObject = objeto;
			}
		}

		public Compresion(object objeto, CompressionType CompressionProvider)
		{
			this.CompressionProvider = CompressionProvider;
			if (objeto != null)
			{
				SetObject = objeto;
			}
		}

		private void CompresNowZip()
		{
			Deflater deflater = new Deflater(Deflater.BEST_COMPRESSION, noHeaderOrFooter: true);
			new MemoryStream();
			byte[] array = new byte[m_streaminput.Length];
			int num = 0;
			try
			{
				deflater.SetInput(m_byteinput);
				deflater.Finish();
				num = deflater.Deflate(array);
				if (num == 0)
				{
					while (!deflater.IsFinished)
					{
						if (deflater.IsNeedingInput)
						{
							new Exception("Tamaño muy pequeño para comprimir");
							break;
						}
						num = deflater.Deflate(array);
						Thread.Sleep(2000);
					}
				}
				deflater.Flush();
			}
			catch (ZipException)
			{
				m_byteoutput = null;
				m_streamoutput = null;
			}
			catch (Exception)
			{
				m_byteoutput = null;
				m_streamoutput = null;
			}
			finally
			{
				m_byteoutput = null;
				m_byteoutput = new byte[num];
				m_streamoutput = new MemoryStream(num);
				m_streamoutput.Write(array, 0, num);
				m_streamoutput.Seek(0L, SeekOrigin.Begin);
				m_streamoutput.Read(m_byteoutput, 0, num);
				m_streamoutput.Seek(0L, SeekOrigin.Begin);
			}
		}

		private void CompresNowGZip()
		{
			Stream stream = null;
			Stream stream2 = new MemoryStream();
			try
			{
				stream = new GZipOutputStream(stream2);
				stream.Write(m_byteinput, 0, m_byteinput.Length);
				(stream as GZipOutputStream).Finish();
				stream.Flush();
			}
			catch (ZipException)
			{
				m_byteoutput = null;
				m_streamoutput = null;
			}
			finally
			{
				stream2.Seek(0L, SeekOrigin.Begin);
				m_byteoutput = null;
				m_byteoutput = new byte[stream2.Length];
				stream2.Read(m_byteoutput, 0, (int)stream2.Length);
				m_streamoutput = null;
				m_streamoutput = new MemoryStream(m_byteoutput);
			}
		}
	}
	public class Descompresion
	{
		private static CompressionType m_CompressionProvider = CompressionType.Zip;

		private Stream m_streaminput = null;

		private Stream m_streamoutput = null;

		private byte[] m_byteinput = new byte[10];

		private byte[] m_byteoutput = new byte[10];

		private uint m_legth_decompressed = 0u;

		public Stream SetStream
		{
			set
			{
				m_byteinput = null;
				m_byteinput = new byte[value.Length];
				value.Seek(0L, SeekOrigin.Begin);
				value.Read(m_byteinput, 0, (int)value.Length);
				m_streaminput = null;
				m_streaminput = new MemoryStream(m_byteinput);
			}
		}

		public byte[] SetArray
		{
			set
			{
				m_byteinput = null;
				m_byteinput = new byte[value.Length];
				m_byteinput = value;
				m_streaminput = new MemoryStream(value);
			}
		}

		public Stream ToStream => m_streamoutput;

		public byte[] ToArray => m_byteoutput;

		public CompressionType CompressionProvider
		{
			get
			{
				return m_CompressionProvider;
			}
			set
			{
				m_CompressionProvider = value;
			}
		}

		public uint SetLeght
		{
			set
			{
				m_legth_decompressed = value;
			}
		}

		public Descompresion()
		{
		}

		public Descompresion(Stream Input)
		{
			if (Input != null)
			{
				SetStream = Input;
				DecompressNow();
			}
		}

		public Descompresion(Stream Input, CompressionType CompressionProvider)
		{
			this.CompressionProvider = CompressionProvider;
			if (Input != null)
			{
				SetStream = Input;
				DecompressNow();
			}
		}

		public Descompresion(Stream Input, CompressionType CompressionProvider, uint LegthDecompressed)
		{
			this.CompressionProvider = CompressionProvider;
			if (LegthDecompressed != 0)
			{
				m_legth_decompressed = LegthDecompressed;
			}
			if (Input != null)
			{
				SetStream = Input;
				DecompressNow();
			}
		}

		public Descompresion(byte[] DataInput)
		{
			if (DataInput != null)
			{
				SetArray = DataInput;
				DecompressNow();
			}
		}

		public Descompresion(byte[] DataInput, CompressionType CompressionProvider)
		{
			this.CompressionProvider = CompressionProvider;
			if (DataInput != null)
			{
				SetArray = DataInput;
				DecompressNow();
			}
		}

		public Descompresion(byte[] DataInput, CompressionType CompressionProvider, uint LegthDecompressed)
		{
			this.CompressionProvider = CompressionProvider;
			if (LegthDecompressed != 0)
			{
				m_legth_decompressed = LegthDecompressed;
			}
			if (DataInput != null)
			{
				SetArray = DataInput;
				DecompressNow();
			}
		}

		public void DecompressNow()
		{
			if (m_streaminput == null)
			{
				new Exception("Input is null!!");
			}
			else if (CompressionProvider == CompressionType.Zip)
			{
				DecompresNowZip();
			}
			else if (CompressionProvider == CompressionType.GZip)
			{
				DecompresNowGZip();
			}
		}

		private void DecompresNowZip()
		{
			Inflater inflater = new Inflater(noHeader: true);
			byte[] array = new byte[1];
			array = ((m_legth_decompressed == 0) ? new byte[m_streaminput.Length * 3] : new byte[m_legth_decompressed]);
			int num = 0;
			try
			{
				inflater.SetInput(m_byteinput);
				num = inflater.Inflate(array);
				if (num != 0)
				{
					return;
				}
				while (!inflater.IsFinished)
				{
					if (inflater.IsNeedingInput)
					{
						new Exception("Se necesitan mas datos, se han perdido?");
						break;
					}
					if (inflater.IsNeedingDictionary)
					{
						new Exception("Falta el diccionario");
						break;
					}
					Thread.Sleep(2000);
					num = inflater.Inflate(array);
				}
			}
			catch (ZipException)
			{
				m_byteoutput = null;
				m_streamoutput = null;
			}
			finally
			{
				m_byteoutput = null;
				m_byteoutput = new byte[num];
				m_streamoutput = null;
				m_streamoutput = new MemoryStream(num);
				m_streamoutput.Write(array, 0, num);
				m_streamoutput.Seek(0L, SeekOrigin.Begin);
				m_streamoutput.Read(m_byteoutput, 0, num);
				m_streamoutput.Seek(0L, SeekOrigin.Begin);
			}
		}

		private void DecompresNowGZip()
		{
			int num = 0;
			int num2 = 0;
			byte[] array = new byte[1];
			array = ((m_legth_decompressed == 0) ? new byte[m_streaminput.Length * 3] : new byte[m_legth_decompressed]);
			m_streaminput.Seek(0L, SeekOrigin.Begin);
			Stream stream = new GZipInputStream(m_streaminput);
			try
			{
				while (true)
				{
					num2 = stream.Read(array, 0, array.Length);
					if (num2 > 0)
					{
						num += num2;
						num2 = num;
						continue;
					}
					break;
				}
			}
			catch (ZipException)
			{
				num2 = 0;
			}
			finally
			{
				stream.Read(array, 0, num);
				stream.Flush();
				m_streamoutput = null;
				m_streamoutput = new MemoryStream(num);
				m_streamoutput.Write(array, 0, num);
				m_byteoutput = null;
				m_byteoutput = new byte[num];
				m_streamoutput.Seek(0L, SeekOrigin.Begin);
				m_streamoutput.Read(m_byteoutput, 0, num);
				m_streamoutput.Seek(0L, SeekOrigin.Begin);
			}
		}
	}
	internal class CCachedBlock
	{
		public CElement Element;

		public uint StartOffset;

		public uint EndOffset;

		public byte[] Key;

		public string HostPort;

		public uint RealStartOffset;

		public uint RealEndOffset;

		public uint ID;

		public uint IPClient;

		public ushort PortClient;

		public CCachedBlock(CCmdCachedBlock block, CClient client2)
		{
			Element = CKernel.FilesList[block.FileHash];
			StartOffset = block.StartOffset;
			EndOffset = block.EndOffset;
			RealStartOffset = StartOffset;
			RealEndOffset = EndOffset;
			ID = block.Id;
			if (Element == null || Element.File.Completed || Element.File.FileStatus != Protocol.FileState.Ready || !Element.File.GetNewBlock(ref RealStartOffset, ref RealEndOffset))
			{
				Element = null;
				CLog.Log(Constants.Log.Verbose, "Cached block not needed");
				return;
			}
			Key = block.RemoteKey;
			string text = new IPAddress(block.IPClient).ToString();
			HostPort = text + ":" + block.PortClient;
			IPClient = block.IPClient;
			PortClient = block.PortClient;
		}
	}
	internal class CWebCache
	{
		private ArrayList m_PendingBlocks;

		private Thread m_WebCacheThread;

		private uint m_WebCacheIP;

		private ushort m_WebCachePort;

		private bool m_RuningOK;

		private string m_Name;

		private int m_WebCacheErrors;

		private int m_ConcurrentTransfers;

		private Random rnd;

		private ArrayList m_SuccessWebcacheBlocks;

		private ArrayList m_FailedWebcacheBlocks;

		private DateTime m_LastNameLookup;

		public bool WebCacheMaxErrors => m_WebCacheErrors > 10;

		public ArrayList SucceddBlocks => m_SuccessWebcacheBlocks;

		public string Name => m_Name;

		public bool RuningOK => m_RuningOK;

		public uint IP
		{
			get
			{
				if (DateTime.Now - m_LastNameLookup > new TimeSpan(0, 15, 0))
				{
					try
					{
						m_LastNameLookup = DateTime.Now;
						IPHostEntry hostByName = Dns.GetHostByName(m_Name);
						if (hostByName.AddressList.Length > 0)
						{
							m_WebCacheIP = BitConverter.ToUInt32(hostByName.AddressList[0].GetAddressBytes(), 0);
						}
					}
					catch
					{
					}
				}
				return m_WebCacheIP;
			}
		}

		public ushort Port => m_WebCachePort;

		public bool AllowNewTransfer
		{
			get
			{
				int num = rnd.Next(100);
				if (m_ConcurrentTransfers == 0)
				{
					return num <= 10;
				}
				return false;
			}
		}

		public int DecConcurrentTransfers()
		{
			if (m_ConcurrentTransfers > 0)
			{
				m_ConcurrentTransfers--;
			}
			return m_ConcurrentTransfers;
		}

		public int IncConcurrentTransfers()
		{
			m_ConcurrentTransfers++;
			return m_ConcurrentTransfers;
		}

		public CWebCache()
		{
			m_LastNameLookup = DateTime.MinValue;
		}

		public void StartWebCache()
		{
			m_PendingBlocks = new ArrayList();
			rnd = new Random();
			m_WebCacheErrors = 0;
			m_ConcurrentTransfers = 0;
			m_Name = "";
			m_RuningOK = CKernel.Preferences.GetBool("WebCacheEnabled");
			if (!m_RuningOK)
			{
				return;
			}
			IPHostEntry hostByName;
			try
			{
				m_Name = CKernel.Preferences.GetString("WebCacheProxy");
				if (m_Name == null)
				{
					m_Name = "";
				}
				if (m_Name.Length <= 0)
				{
					m_RuningOK = false;
					return;
				}
				hostByName = Dns.GetHostByName(m_Name);
			}
			catch
			{
				CLog.Log(Constants.Log.Info, "The Webcache name is not valid");
				m_RuningOK = false;
				return;
			}
			if (hostByName.AddressList.Length > 0)
			{
				m_WebCacheIP = BitConverter.ToUInt32(hostByName.AddressList[0].GetAddressBytes(), 0);
				m_LastNameLookup = DateTime.Now;
				m_WebCachePort = CKernel.Preferences.GetUShort("WebCacheProxyPort");
				m_WebCacheThread = new Thread(m_Process);
				m_WebCacheThread.Name = "WebCacheThread";
				m_WebCacheThread.Start();
			}
			else
			{
				CLog.Log(Constants.Log.Info, "Invalid webcache configured");
				m_RuningOK = false;
			}
		}

		public void EndWebCache()
		{
			try
			{
				if (m_WebCacheThread != null && m_WebCacheThread.IsAlive)
				{
					m_WebCacheThread.Abort();
				}
			}
			catch
			{
			}
		}

		public void ReStartWebCache()
		{
			EndWebCache();
			StartWebCache();
		}

		public void AddCachedBlock(CCmdCachedBlock cachedBlock, CClient client)
		{
			if (!m_RuningOK)
			{
				return;
			}
			if (client == null)
			{
				CLog.Log(Constants.Log.Verbose, "Cached block de un cliente desconocido");
			}
			if (BlockFailedBefore(cachedBlock))
			{
				return;
			}
			CCachedBlock cCachedBlock = new CCachedBlock(cachedBlock, client);
			bool flag = false;
			if (cCachedBlock.Element == null)
			{
				return;
			}
			for (int i = 0; i < m_PendingBlocks.Count; i++)
			{
				if (((CCachedBlock)m_PendingBlocks[i]).StartOffset == cCachedBlock.StartOffset && ((CCachedBlock)m_PendingBlocks[i]).EndOffset == cCachedBlock.EndOffset && ((CCachedBlock)m_PendingBlocks[i]).Key[0] == cCachedBlock.Key[0])
				{
					flag = true;
					CLog.Log(Constants.Log.Verbose, "Cached block already added");
					break;
				}
			}
			if (!flag)
			{
				m_PendingBlocks.Add(cCachedBlock);
			}
		}

		private bool BlockFailedBefore(CCmdCachedBlock cachedBlock)
		{
			if (m_FailedWebcacheBlocks == null || m_FailedWebcacheBlocks.Count == 0)
			{
				return false;
			}
			for (int i = 0; i < m_FailedWebcacheBlocks.Count; i++)
			{
				CCachedBlock cCachedBlock = (CCachedBlock)m_FailedWebcacheBlocks[i];
				if (cachedBlock.StartOffset == cCachedBlock.StartOffset && cachedBlock.EndOffset == cCachedBlock.EndOffset && cachedBlock.RemoteKey[0] == cCachedBlock.Key[0] && cachedBlock.RemoteKey[1] == cCachedBlock.Key[1])
				{
					CLog.Log(Constants.Log.Verbose, "Ignored previous failed block");
					return true;
				}
			}
			return false;
		}

		private void m_Process()
		{
			CCachedBlock cCachedBlock = null;
			CWebCacheClient cWebCacheClient = null;
			while (m_WebCacheThread.IsAlive)
			{
				if (m_PendingBlocks.Count > 0 && cCachedBlock == null)
				{
					cCachedBlock = (CCachedBlock)m_PendingBlocks[0];
					m_PendingBlocks.RemoveAt(0);
					if (cCachedBlock.Element.File != null)
					{
						if (cCachedBlock.Element.File.FileStatus == Protocol.FileState.Ready)
						{
							cWebCacheClient = new CWebCacheClient(cCachedBlock);
						}
						else
						{
							cCachedBlock.Element.File.RemoveRequestedBlock(cCachedBlock.RealStartOffset, cCachedBlock.RealEndOffset);
							cCachedBlock = null;
						}
					}
					else
					{
						cCachedBlock = null;
					}
				}
				if (cWebCacheClient != null && cWebCacheClient.ConnectionEnded)
				{
					if (cWebCacheClient.Success)
					{
						if (m_SuccessWebcacheBlocks == null)
						{
							m_SuccessWebcacheBlocks = new ArrayList();
						}
						if (m_SuccessWebcacheBlocks.Count > 400)
						{
							m_SuccessWebcacheBlocks.RemoveAt(0);
						}
						m_SuccessWebcacheBlocks.Add(cCachedBlock);
					}
					else
					{
						if (m_FailedWebcacheBlocks == null)
						{
							m_FailedWebcacheBlocks = new ArrayList();
						}
						if (m_FailedWebcacheBlocks.Count > 400)
						{
							m_FailedWebcacheBlocks.RemoveAt(0);
						}
						cCachedBlock.Element = null;
						m_FailedWebcacheBlocks.Add(cCachedBlock);
					}
					cCachedBlock = null;
					cWebCacheClient = null;
					CLog.Log(Constants.Log.Verbose, "Cache blocks on queue: " + m_PendingBlocks.Count);
				}
				Thread.Sleep(100);
			}
		}

		public int IncWebCacheErrors()
		{
			return ++m_WebCacheErrors;
		}

		public void ResetWebCacheErrors()
		{
			m_WebCacheErrors = 0;
		}
	}
	internal class CWebCacheClient : CClient
	{
		private CCachedBlock m_CachedBlock;

		private int m_Completado;

		public bool ConnectionEnded => m_Completado > 0;

		public bool Success => m_Completado > 1;

		public CWebCacheClient(CCachedBlock block)
			: base(CKernel.WebCache.Port, CKernel.WebCache.IP, 0u, 0, block.Element.File.FileHash)
		{
			if (block.Element.File == null)
			{
				m_Completado = 1;
				m_DownloadState = Protocol.DownloadState.None;
				m_WebCacheClientConnection = null;
				return;
			}
			m_CachedBlock = block;
			m_Software = 54u;
			m_DownloadElement = block.Element;
			CKernel.FilesList[DownFileHash].SourcesList.AddSource(this, ignoreMax: true);
			m_WebCacheClientConnection = new CWebCacheClientConnection(CKernel.WebCache.IP, CKernel.WebCache.Port, this);
			m_ARC4Encoder = new CMARC4Decoder(block.Key);
			byte[] inArray = m_ARC4Encoder.Decript(m_DownloadElement.File.FileHash);
			string text = Convert.ToBase64String(inArray);
			text = text.TrimEnd(new char[1] { '=' });
			text.Replace('/', '_');
			m_DownloadBlocks = new ArrayList();
			CFileBlock value = new CFileBlock
			{
				start = block.StartOffset,
				end = block.EndOffset,
				FileHash = DownFileHash,
				position = block.StartOffset
			};
			m_DownloadBlocks.Add(value);
			m_Completado = 0;
			m_UserName = CKernel.WebCache.Name;
			m_DownloadState = Protocol.DownloadState.Downloading;
			m_WebCacheClientConnection.GetURL(block.HostPort, "", block.StartOffset, block.EndOffset, text, 0u);
		}

		public override void OnDisconnectWebCacheDown(int reason)
		{
			if (m_Completado == 0)
			{
				m_Completado = 1;
			}
			m_DownloadState = Protocol.DownloadState.None;
			m_WebCacheClientConnection = null;
			m_CleanWebCacheBlocks();
			DownFileHash = null;
			if (m_DownloadElement != null)
			{
				m_DownloadElement.SourcesList.RemoveSource(this);
			}
		}

		protected void m_CleanWebCacheBlocks()
		{
			if (m_DownloadBlocks.Count > 0)
			{
				m_DownloadElement.File.RemoveRequestedBlock(m_CachedBlock.RealStartOffset, m_CachedBlock.RealEndOffset);
			}
			m_DownloadBlocks.Clear();
		}

		public override void ReceiveBlockWebCache(uint start, uint end, byte[] packet)
		{
			m_DownloadedBytes += (uint)packet.Length;
			CReceivedBlock cReceivedBlock = new CReceivedBlock();
			cReceivedBlock.Start = start;
			cReceivedBlock.End = end;
			cReceivedBlock.FileHash = DownFileHash;
			byte[] data = m_ARC4Encoder.Decript(packet);
			cReceivedBlock.Data = data;
			m_ProcessCacheReceivedBlock(cReceivedBlock);
		}

		private void m_ProcessCacheReceivedBlock(CReceivedBlock receivedBlock)
		{
			int i = 0;
			CKernel.GlobalStatistics.IncSessionDownWebCache(receivedBlock.Data.Length);
			lock (m_DownloadBlocks)
			{
				for (; i < m_DownloadBlocks.Count; i++)
				{
					CFileBlock cFileBlock = (CFileBlock)m_DownloadBlocks[i];
					if (cFileBlock.start > receivedBlock.Start || cFileBlock.end + 1 < receivedBlock.End)
					{
						continue;
					}
					if (cFileBlock.buffer == null)
					{
						cFileBlock.buffer = new byte[cFileBlock.end + 1 - cFileBlock.start];
					}
					cFileBlock.position = receivedBlock.End;
					Buffer.BlockCopy(receivedBlock.Data, 0, cFileBlock.buffer, (int)(receivedBlock.Start - cFileBlock.start), (int)(receivedBlock.End - receivedBlock.Start));
					if (cFileBlock.end + 1 == receivedBlock.End)
					{
						receivedBlock.Data = null;
						receivedBlock = null;
						bool flag;
						if (m_CachedBlock.RealStartOffset == cFileBlock.start && m_CachedBlock.RealEndOffset == cFileBlock.end)
						{
							CLog.Log(Constants.Log.Verbose, "Writted complete webcache block " + m_DownloadElement.File.FileName + " size:" + (m_CachedBlock.RealEndOffset - m_CachedBlock.RealStartOffset + 1));
							flag = m_DownloadElement.File.WriteBlock(m_CachedBlock.RealStartOffset, m_CachedBlock.RealEndOffset, cFileBlock.buffer);
							m_Completado = 2;
							m_DownloadState = Protocol.DownloadState.None;
						}
						else
						{
							CLog.Log(Constants.Log.Verbose, "Writted webcache truncated block " + m_DownloadElement.File.FileName + " size:" + (m_CachedBlock.RealEndOffset - m_CachedBlock.RealStartOffset + 1));
							byte[] array = new byte[m_CachedBlock.RealEndOffset - m_CachedBlock.RealStartOffset + 1];
							Buffer.BlockCopy(cFileBlock.buffer, (int)(m_CachedBlock.RealStartOffset - cFileBlock.start), array, 0, array.Length);
							flag = m_DownloadElement.File.WriteBlock(m_CachedBlock.RealStartOffset, m_CachedBlock.RealEndOffset, array);
							m_Completado = 2;
							m_DownloadState = Protocol.DownloadState.None;
						}
						if (!flag)
						{
							m_DownloadElement.File.RemoveRequestedBlock(cFileBlock.start, cFileBlock.end);
							CKernel.FilesList.StopFile(m_DownloadElement.File.FileHash);
						}
						if (m_DownloadElement != null)
						{
							m_DownloadElement.Statistics.IncSessionDownloadWebCache(cFileBlock.end - cFileBlock.start + 1);
						}
						cFileBlock.buffer = null;
						cFileBlock = null;
						if (m_DownloadBlocks.Count > 0)
						{
							m_DownloadBlocks.RemoveAt(i);
						}
					}
					break;
				}
			}
		}
	}
	internal class CWebCacheClientConnection : CConnection
	{
		private bool m_HeaderReceived;

		private StringCollection m_Headers;

		private uint m_blockBytesReceived;

		private uint blockStart;

		private uint blockEnd;

		private bool m_ErrorNotified;

		public bool IsProxyConnection
		{
			get
			{
				if (m_Client != null)
				{
					return m_Client.SoftwareID == 54;
				}
				return false;
			}
		}

		public CWebCacheClientConnection(uint IP, ushort port, CClient in_Client)
			: base(IP, port, in_Client)
		{
			m_HeaderReceived = false;
			m_Headers = new StringCollection();
			m_blockBytesReceived = 0u;
			m_ErrorNotified = false;
			if (!IsProxyConnection)
			{
				CKernel.WebCache.IncConcurrentTransfers();
			}
		}

		private string BuildClientHeader(string URL, string hostPort, string remoteSlaveKey, uint webCacheDownloadId)
		{
			string text = "GET " + URL + " HTTP/1.1\r\n";
			text = text + "Host: " + hostPort + "\r\n";
			text += "Cache-Control: max-age=0\r\n";
			text += "Proxy-Connection: keep-alive\r\n";
			string text2 = text;
			text = text2 + "Pragma: IDs=" + webCacheDownloadId + "|" + remoteSlaveKey + "\r\n";
			object obj = text;
			text = string.Concat(obj, "User-Agent: lphant", 2u.ToString(), ".", 8u, "\r\n");
			return text + "\r\n";
		}

		private string BuildDirectProxyHeader(string URL, string hostPort)
		{
			string text = "GET " + URL + " HTTP/1.1\r\n";
			text = text + "Host: " + hostPort + "\r\n";
			text += "Cache-Control: only-if-cached\r\n";
			text += "Connection: close\r\nProxy-Connection: close\r\n";
			object obj = text;
			text = string.Concat(obj, "User-Agent: lphant", 2u.ToString(), ".", 8u, "\r\n");
			return text + "\r\n";
		}

		public bool GetURL(string hostPort, string remoteSlaveKey, uint start, uint end, string filehash, uint webCacheDownloadId)
		{
			if (m_HeaderReceived)
			{
				return false;
			}
			string uRL = "http://" + hostPort + "/encryptedData/" + start + "-" + end + "/" + filehash + ".htm";
			blockStart = start;
			blockEnd = end;
			string s = ((!IsProxyConnection) ? BuildClientHeader(uRL, hostPort, remoteSlaveKey, webCacheDownloadId) : BuildDirectProxyHeader(uRL, hostPort));
			stSendingPacket stSendingPacket = new stSendingPacket();
			stSendingPacket.Packet = Encoding.Default.GetBytes(s);
			stSendingPacket.Freed = !base.Connected;
			m_SendPacketList.Add(stSendingPacket);
			m_ResetTimeOut();
			if (!base.Connected)
			{
				CLog.Log(Constants.Log.Verbose, "Opening new connection");
				Connect();
			}
			else
			{
				CLog.Log(Constants.Log.Verbose, "Pidiendo bloque, ya conectado");
				FreeDataBlock();
			}
			return true;
		}

		private bool m_ProcessHeaders()
		{
			if (m_Headers[0].IndexOf("200") < 0)
			{
				return false;
			}
			StringEnumerator enumerator = m_Headers.GetEnumerator();
			try
			{
				while (enumerator.MoveNext())
				{
					string current = enumerator.Current;
					if (current.ToLower().IndexOf("content-length:") < 0)
					{
						continue;
					}
					try
					{
						uint num = Convert.ToUInt32(current.Substring(current.IndexOf(':') + 1));
						if (num != blockEnd - blockStart + 1)
						{
							CLog.Log(Constants.Log.Verbose, "Content length mistmatch");
							return false;
						}
					}
					catch
					{
						CLog.Log(Constants.Log.Verbose, "Error reading content length");
					}
				}
			}
			finally
			{
				if (enumerator is IDisposable disposable)
				{
					disposable.Dispose();
				}
			}
			return true;
		}

		protected override bool m_ProcessReceptionStream(ref bool handleConnection)
		{
			if (!m_HeaderReceived)
			{
				m_ReceptionStream.Seek(0L, SeekOrigin.Begin);
				StreamReader streamReader = new StreamReader(m_ReceptionStream);
				m_Headers.Clear();
				try
				{
					int num = 0;
					string text = streamReader.ReadLine();
					while (text != "")
					{
						m_Headers.Add(text);
						num += text.Length + 2;
						text = streamReader.ReadLine();
					}
					if (text.Length == 0)
					{
						if (!m_ProcessHeaders())
						{
							OnConnectionFail(400);
							return false;
						}
						num += 2;
						m_HeaderReceived = true;
						byte[] array = new byte[m_ReceptionStream.Length - num];
						m_ReceptionStream.Seek(num, SeekOrigin.Begin);
						m_ReceptionStream.Read(array, 0, array.Length);
						m_ReceptionStream.SetLength(0L);
						m_ReceptionStream.Write(array, 0, array.Length);
					}
				}
				catch
				{
				}
				m_ReceptionStream.Seek(0L, SeekOrigin.End);
			}
			else
			{
				byte[] array2 = new byte[m_ReceptionStream.Length];
				m_ReceptionStream.Seek(0L, SeekOrigin.Begin);
				m_ReceptionStream.Read(array2, 0, (int)m_ReceptionStream.Length);
				if ((int)m_blockBytesReceived + (int)m_ReceptionStream.Length == (int)(blockEnd - blockStart + 1))
				{
					m_HeaderReceived = false;
				}
				m_Client.ReceiveBlockWebCache(blockStart + m_blockBytesReceived, (uint)(blockStart + m_blockBytesReceived + array2.Length), array2);
				if (!m_HeaderReceived)
				{
					m_blockBytesReceived = 0u;
					CLog.Log(Constants.Log.Verbose, "Downloaded block via web cache");
				}
				else
				{
					m_blockBytesReceived += (uint)(int)m_ReceptionStream.Length;
				}
				m_ReceptionStream.SetLength(0L);
			}
			return false;
		}

		private void OnConnectionFail(int reason)
		{
			if (!IsProxyConnection)
			{
				CKernel.WebCache.DecConcurrentTransfers();
			}
			if (m_Client != null && !m_ErrorNotified)
			{
				m_ErrorNotified = true;
				m_Client.OnDisconnectWebCacheDown(reason);
			}
			CloseConnection();
		}

		protected override void OnConnectionFail(byte reason)
		{
			OnConnectionFail(reason);
		}
	}
	internal class CWebCacheServerConnection : CConnection
	{
		private StringCollection m_Headers;

		private int m_HeaderLength;

		public int HeaderLength => m_HeaderLength;

		public CWebCacheServerConnection(Socket in_Socket, MemoryStream in_ReceptionStream)
			: base(in_Socket, in_ReceptionStream)
		{
			m_ProcessRequest();
		}

		protected override void OnPacketReceived(IAsyncResult ar)
		{
			int num = 0;
			try
			{
				num = m_socket.EndReceive(ar);
				if (num == 0 || m_ReceptionPacket == null)
				{
					OnConnectionFail(3);
					return;
				}
			}
			catch
			{
				OnConnectionFail(2);
				return;
			}
			m_ReceptionStream.Write(m_ReceptionPacket, 0, num);
			m_ProcessRequest();
		}

		private void m_ProcessRequest()
		{
			m_ResetTimeOut();
			m_ReceptionStream.Seek(0L, SeekOrigin.Begin);
			StreamReader streamReader = new StreamReader(m_ReceptionStream);
			string text = "";
			bool flag = true;
			m_Headers = new StringCollection();
			try
			{
				text = streamReader.ReadLine();
				string localSlaveKey = "";
				while (text != null && text.Length > 0)
				{
					m_Headers.Add(text);
					m_HeaderLength += text.Length + 2;
					if (text.IndexOf("Pragma: IDs=") == 0)
					{
						string text2 = text.Substring(text.IndexOf('=') + 1);
						string[] array = text2.Split(new char[1] { '|' });
						uint id = Convert.ToUInt32(array[0]);
						localSlaveKey = ((array[1].IndexOf(',') < 0) ? array[1] : array[1].Substring(0, array[1].IndexOf(',')));
						m_Client = CKernel.ClientsList.GetClientByWebCacheUpId(id);
					}
					try
					{
						text = streamReader.ReadLine();
						if (text == null)
						{
							flag = false;
						}
					}
					catch
					{
						flag = false;
						break;
					}
				}
				if (!flag)
				{
					m_ReceptionStream.Seek(0L, SeekOrigin.End);
					ReceivePacket();
					return;
				}
				if (m_Client != null)
				{
					Regex regex = new Regex("GET /encryptedData/(?<start>[0-9]+)-(?<end>[0-9]+)/(?<encHash>.*).htm HTTP/(?<major>[0-9]+).(?<minor>[0-9]+)");
					Match match = regex.Match(m_Headers[0]);
					string value = match.Result("${start}");
					string value2 = match.Result("${end}");
					string strEncHash = match.Result("${encHash}");
					uint num = Convert.ToUInt32(value);
					uint num2 = Convert.ToUInt32(value2);
					if (num > num2)
					{
						OnConnectionFail(416);
					}
					if (!m_Client.ProcessRequestPartsWebCache(this, num, num2, strEncHash, localSlaveKey))
					{
						OnConnectionFail(404);
						return;
					}
					m_ReceptionStream.Close();
					m_ReceptionStream = new MemoryStream();
					ReceivePacket();
					return;
				}
				bool flag2 = false;
				if (CKernel.Preferences.GetBool("WebInterfaceEnabled"))
				{
					try
					{
						string text3 = "";
						string text4 = "";
						string text5 = "";
						if (m_Headers[0] == "GET / HTTP/1.1")
						{
							text3 = "logon";
							text4 = "asp";
							text5 = "";
						}
						else if (m_Headers[0] == "GET /favicon.ico HTTP/1.1")
						{
							text3 = "favicon";
							text4 = "ico";
							text5 = "";
						}
						else
						{
							Regex regex2 = new Regex("GET /WebInterface/(?<requestPath>\\w+)\\.(?<requestExtension>\\w+)(?<queryString>.*) HTTP/(?<major>[0-9]+).(?<minor>[0-9]+)");
							Match match2 = regex2.Match(m_Headers[0]);
							text3 = match2.Result("${requestPath}");
							text4 = match2.Result("${requestExtension}");
							text5 = match2.Result("${queryString}");
						}
						string cookie = "";
						StringEnumerator enumerator = m_Headers.GetEnumerator();
						try
						{
							while (enumerator.MoveNext())
							{
								string current = enumerator.Current;
								if (current.Substring(0, 6) == "Cookie")
								{
									cookie = current.Substring(8);
								}
							}
						}
						finally
						{
							if (enumerator is IDisposable disposable)
							{
								disposable.Dispose();
							}
						}
						flag2 = true;
						CLog.Log(Constants.Log.Verbose, "Requested:" + m_Headers[0]);
						CKernel.WebServer.ProcessRequest(text3, text4, cookie, text5, this);
					}
					catch (Exception)
					{
						CLog.Log(Constants.Log.Verbose, "Requested object not found: " + m_Headers[0]);
						OnConnectionFail(404);
					}
				}
				if (!flag2 && flag)
				{
					OnConnectionFail(404);
				}
				m_ReceptionStream.Close();
				m_ReceptionStream = new MemoryStream();
				ReceivePacket();
			}
			catch (Exception ex2)
			{
				CLog.Log(Constants.Log.Info, ex2.ToString());
				OnConnectionFail(400);
			}
		}

		protected override void OnConnectionFail(byte reason)
		{
			OnConnectionFail(reason);
		}

		private void OnConnectionFail(int reason)
		{
			try
			{
				if (m_Client != null)
				{
					m_Client.OnDisconnectWebCache(reason);
				}
				if ((reason == 400 || reason == 416 || reason == 404) && m_socket.Connected)
				{
					MemoryStream memoryStream = new MemoryStream();
					StreamWriter streamWriter = new StreamWriter(memoryStream);
					streamWriter.Write("HTTP/1.1 " + reason + "\r\n");
					streamWriter.Write("Content-Length: 0\r\n");
					streamWriter.Write("\r\n");
					m_socket.Send(memoryStream.ToArray());
				}
			}
			catch
			{
			}
			CloseConnection();
		}
	}
}
namespace eLePhant.TelnetInterface
{
	public class CTelnetListener : TcpListener
	{
		private const int MAX_TELNET_SESSIONS = 10;

		private Thread m_ServerThread;

		private ArrayList m_Connections;

		public new bool Start()
		{
			bool result;
			try
			{
				m_ServerThread = new Thread(m_ListenerProc);
				m_ServerThread.Name = "Telnet listener";
				base.Start();
				result = true;
				m_ServerThread.Start();
			}
			catch
			{
				result = false;
				CLog.Log(Constants.Log.Verbose, "PORT_INUSE", 4662);
			}
			return result;
		}

		public new void Stop()
		{
			try
			{
				base.Stop();
				foreach (Socket connection in m_Connections)
				{
					if (connection != null)
					{
						connection.Shutdown(SocketShutdown.Both);
						connection.Close();
					}
				}
				m_Connections.Clear();
				if (m_ServerThread != null && m_ServerThread.IsAlive)
				{
					m_ServerThread.Abort();
				}
			}
			catch
			{
			}
		}

		public CTelnetListener(ushort port)
			: base(IPAddress.Any, port)
		{
			m_Connections = new ArrayList();
		}

		public CTelnetListener()
			: base(IPAddress.Any, 2003)
		{
			m_Connections = new ArrayList();
			base.Server.SetSocketOption(SocketOptionLevel.Socket, SocketOptionName.ReuseAddress, 1);
		}

		private void m_ListenerProc()
		{
			Thread.Sleep(1000);
			while (m_ServerThread.IsAlive && base.Active)
			{
				Socket socket = null;
				try
				{
					socket = AcceptSocket();
					socket.Blocking = true;
				}
				catch
				{
				}
				if (socket != null)
				{
					if (m_Connections.Count >= 10)
					{
						Socket socket2 = (Socket)m_Connections[0];
						m_Connections.Remove(socket2);
						socket2.Shutdown(SocketShutdown.Both);
						socket2.Close();
						socket2 = null;
					}
					m_Connections.Add(socket);
					Thread thread = new Thread(m_SessionProc);
					thread.Start();
					Thread.Sleep(3000);
				}
			}
		}

		~CTelnetListener()
		{
			base.Stop();
			try
			{
				if (m_ServerThread != null && m_ServerThread.IsAlive)
				{
					m_ServerThread.Abort();
				}
			}
			catch
			{
			}
		}

		private void m_SessionProc()
		{
			Socket socket = (Socket)m_Connections[m_Connections.Count - 1];
			NetworkStream networkStream = new NetworkStream(socket);
			CTelnetSession cTelnetSession = null;
			try
			{
				cTelnetSession = new CTelnetSession(CKernel.InterfaceGateway[0], networkStream, networkStream, in_IsLocal: false);
			}
			catch
			{
				cTelnetSession?.DisconnectSession();
			}
			if (m_Connections.Contains(socket))
			{
				m_Connections.Remove(socket);
			}
			try
			{
				if (socket != null)
				{
					socket.Shutdown(SocketShutdown.Both);
					socket.Close();
					socket = null;
				}
			}
			catch
			{
			}
		}
	}
	public class CTelnetSession
	{
		public class FileSorterHelper : IComparable
		{
			public string name;

			public string hash;

			public uint size;

			public uint availability;

			public int CompareTo(object obj)
			{
				FileSorterHelper fileSorterHelper = (FileSorterHelper)obj;
				return hash.CompareTo(fileSorterHelper.hash);
			}
		}

		public class SearchListSorter : IComparer
		{
			public string orderValue = "avaibility";

			public int sortOrder = -1;

			public SortedList listToSort = null;

			public int Compare(object x, object y)
			{
				if (x == null || y == null)
				{
					return 0;
				}
				FileSorterHelper fileSorterHelper = (FileSorterHelper)x;
				FileSorterHelper fileSorterHelper2 = (FileSorterHelper)y;
				switch (orderValue)
				{
				case "size":
					if (fileSorterHelper.size > fileSorterHelper2.size)
					{
						return sortOrder;
					}
					if (fileSorterHelper.size < fileSorterHelper2.size)
					{
						return -sortOrder;
					}
					return 0;
				case "availability":
					if (fileSorterHelper.availability > fileSorterHelper2.availability)
					{
						return sortOrder;
					}
					if (fileSorterHelper.availability < fileSorterHelper2.availability)
					{
						return -sortOrder;
					}
					return 0;
				default:
					return sortOrder * string.Compare(fileSorterHelper.name, fileSorterHelper2.name);
				}
			}
		}

		private const string LPHANT_PROMPT = "lphant> ";

		private const string ANSI_RED = "31m";

		private const string ANSI_LIGHRED = "1;31m";

		private const string ANSI_GREEN = "32m";

		private const string ANSI_LIGHGREEN = "1;32m";

		private const string ANSI_YELLOW = "33m";

		private const string ANSI_BLUE = "34m";

		private const string ANSI_MAGENTA = "35m";

		private const string ANSI_CYAN = "36m";

		private const string ANSI_BOLD = "1m";

		private const int PAGES = 20;

		private CInterfaceGateway krnGateway;

		private int m_SearchCount;

		private bool m_closing;

		private bool m_connecting = false;

		private bool m_lock = false;

		private InterfacePreferences pref;

		private bool m_paging = false;

		private SearchListSorter searchSorter;

		private byte m_MaxPagingTime = 20;

		private DateTime m_LastPaging;

		private string line = "";

		private Stream m_OutStream;

		private Stream m_InStream;

		private SortedList m_SearchList;

		private InterfaceServer[] m_ServerList;

		private SortedList m_FilesList;

		private SortedList m_SharedFilesList;

		private StringCollection m_LogMessage = new StringCollection();

		private bool m_IsLocal;

		public CTelnetSession(CInterfaceGateway in_krnGateway, Stream out_st, Stream in_st, bool in_IsLocal)
		{
			m_IsLocal = in_IsLocal;
			krnGateway = in_krnGateway;
			m_OutStream = out_st;
			m_InStream = in_st;
			m_SearchCount = 10000;
			if (!m_IsLocal)
			{
				try
				{
					m_WriteLine("lphant v" + CKernel.Version + " telnet interface");
					int num = 0;
					bool flag = false;
					char c = Encoding.ASCII.GetChars(new byte[1] { 27 }, 0, 1)[0];
					while (num < 3 && !flag)
					{
						m_WriteColor("Password:", "37;40m");
						m_Write(c + "[30;40m");
						string text = m_ReadLine();
						if (m_closing)
						{
							num = 10;
						}
						if (text.Length > 0)
						{
							flag = krnGateway.CheckPw(text);
							num++;
						}
					}
					if (!flag)
					{
						return;
					}
					m_Write(c + "[37;40m");
				}
				catch
				{
					return;
				}
			}
			krnGateway.OnLogMessage += m_OnLogMessage;
			krnGateway.OnNewSearched += m_OnNewSearched;
			krnGateway.OnEndSearch += m_OnEndSearch;
			pref = krnGateway.GetConfig();
			m_DisplayStart();
			m_ProcessCommand("");
			if (!m_IsLocal)
			{
				m_WriteLine("Disconnecting lphant...");
			}
			DisconnectSession();
		}

		public void AbortRead()
		{
			m_InStream.Close();
		}

		public void DisconnectSession()
		{
			krnGateway.OnLogMessage -= m_OnLogMessage;
			krnGateway.OnNewSearched -= m_OnNewSearched;
		}

		private bool m_ProcessCommand(string line)
		{
			m_closing = false;
			while (!m_closing)
			{
				line = "";
				if (!m_paging || m_MaxPagingTimeReach())
				{
					m_DisplayPrompt();
					line = m_ReadLine();
				}
				switch (line)
				{
				case "exit":
				case "quit":
				case "bye":
				case "close":
					m_closing = true;
					return false;
				case "help":
					m_DisplayHelp();
					continue;
				}
				if (line.StartsWith("connect"))
				{
					if (line.Length == 7)
					{
						m_connecting = true;
						krnGateway.ConnectToaServer();
					}
					else if (m_ServerList == null)
					{
						m_WriteLine("Send 'servers' command before");
					}
					else if (m_ServerList.Length > 0)
					{
						try
						{
							m_connecting = true;
							int num = int.Parse(line.Substring(8));
							InterfaceServer interfaceServer = m_ServerList[num];
							krnGateway.ConnectToServer(interfaceServer.ID, interfaceServer.Port);
						}
						catch
						{
							m_WriteLine("Bad argument");
							m_connecting = false;
						}
					}
				}
				else if (line.StartsWith("files"))
				{
					m_FilesList = new SortedList();
					InterfaceFile[] downloadFileList = krnGateway.GetDownloadFileList();
					foreach (InterfaceFile interfaceFile in downloadFileList)
					{
						if (interfaceFile != null)
						{
							FileSorterHelper fileSorterHelper = new FileSorterHelper();
							fileSorterHelper.name = interfaceFile.Name;
							fileSorterHelper.hash = interfaceFile.strHash;
							fileSorterHelper.size = interfaceFile.Size;
							fileSorterHelper.availability = interfaceFile.MaxSources;
							m_FilesList.Add(fileSorterHelper, interfaceFile);
						}
					}
					m_DisplayFilesList(20, line);
				}
				else if (line == "shared")
				{
					m_SharedFilesList = new SortedList();
					InterfaceFile[] downloadFileList = krnGateway.GetSharedFileList();
					foreach (InterfaceFile interfaceFile2 in downloadFileList)
					{
						if (interfaceFile2 != null)
						{
							FileSorterHelper fileSorterHelper2 = new FileSorterHelper();
							fileSorterHelper2.name = interfaceFile2.Name;
							fileSorterHelper2.hash = interfaceFile2.strHash;
							fileSorterHelper2.size = interfaceFile2.Size;
							fileSorterHelper2.availability = interfaceFile2.MaxSources;
							m_SharedFilesList.Add(fileSorterHelper2, interfaceFile2);
						}
					}
					m_DisplaySharedFilesList(20);
				}
				else if (line.StartsWith("sources "))
				{
					if (m_FilesList == null)
					{
						m_WriteLine("Send 'files' command before");
						continue;
					}
					if (m_FilesList.Count <= 0)
					{
						continue;
					}
					try
					{
						bool filterDownloading = false;
						if (line.IndexOf("/D") >= 0)
						{
							filterDownloading = true;
							line = line.Replace(" /D", "");
						}
						int num2 = int.Parse(line.Substring(8));
						if (num2 <= m_FilesList.Count)
						{
							InterfaceFile interfaceFile3 = (InterfaceFile)m_FilesList.GetByIndex(num2);
							InterfaceClient[] fileSources = krnGateway.GetFileSources(interfaceFile3.strHash);
							if (fileSources == null)
							{
								m_WriteLine("No sources found");
							}
							else
							{
								m_DisplayClients(fileSources, 20, filterDownloading);
							}
						}
					}
					catch
					{
						m_WriteLine("Bad argument");
					}
				}
				else if (line.StartsWith("cancel "))
				{
					if (m_FilesList == null)
					{
						m_WriteLine("Send 'files' command before");
						continue;
					}
					if (m_FilesList.Count <= 0)
					{
						continue;
					}
					try
					{
						int num3 = int.Parse(line.Substring(7));
						if (num3 <= m_FilesList.Count)
						{
							InterfaceFile interfaceFile4 = (InterfaceFile)m_FilesList.GetByIndex(num3);
							m_WriteLine("File will be deleted : " + interfaceFile4.Name);
							m_WriteColor("Delete (y/n) : ", "1;31m");
							StreamReader streamReader = new StreamReader(m_InStream, Encoding.Default);
							string text = streamReader.ReadLine();
							if (text.ToLower() == "y")
							{
								krnGateway.CancelFile(interfaceFile4.strHash);
							}
						}
					}
					catch
					{
						m_WriteLine("Bad argument");
					}
				}
				else if (line.StartsWith("stop "))
				{
					if (m_FilesList == null)
					{
						m_WriteLine("Send 'files' command before");
						continue;
					}
					if (m_FilesList.Count <= 0)
					{
						continue;
					}
					try
					{
						if (line.IndexOf("/all") > 0)
						{
							m_WriteLine("All the files will be stopped !");
							m_WriteColor("Stop all (y/n) : ", "1;31m");
							string text2 = m_ReadLine();
							if (!(text2.ToLower() == "y"))
							{
								continue;
							}
							foreach (InterfaceFile value in m_FilesList.Values)
							{
								krnGateway.StopFile(value.strHash);
							}
							continue;
						}
						int num4 = int.Parse(line.Substring(5));
						if (num4 <= m_FilesList.Count)
						{
							InterfaceFile interfaceFile6 = (InterfaceFile)m_FilesList.GetByIndex(num4);
							m_WriteLine("File will be stopped : " + interfaceFile6.Name);
							m_WriteColor("Stop (y/n) : ", "1;31m");
							StreamReader streamReader2 = new StreamReader(m_InStream, Encoding.Default);
							string text3 = streamReader2.ReadLine();
							if (text3.ToLower() == "y")
							{
								krnGateway.StopFile(interfaceFile6.strHash);
							}
						}
					}
					catch (Exception ex)
					{
						m_WriteLine("Bad argument" + ex.ToString());
					}
				}
				else if (line.StartsWith("resume "))
				{
					if (m_FilesList == null)
					{
						m_WriteLine("Send 'files' command before");
						continue;
					}
					if (m_FilesList.Count <= 0)
					{
						continue;
					}
					try
					{
						if (line.IndexOf("/all") > 0)
						{
							m_WriteLine("All the files will be resumed !");
							m_WriteColor("Resume all (y/n) : ", "1;31m");
							string text4 = m_ReadLine();
							if (!(text4.ToLower() == "y"))
							{
								continue;
							}
							foreach (InterfaceFile value2 in m_FilesList.Values)
							{
								krnGateway.ResumeFile(value2.strHash);
							}
							continue;
						}
						int num5 = int.Parse(line.Substring(7));
						if (num5 <= m_FilesList.Count)
						{
							InterfaceFile interfaceFile8 = (InterfaceFile)m_FilesList.GetByIndex(num5);
							m_WriteLine("File will be resumed : " + interfaceFile8.Name);
							m_WriteColor("Resume (y/n) : ", "1;31m");
							string text5 = m_ReadLine();
							if (text5.ToLower() == "y")
							{
								krnGateway.ResumeFile(interfaceFile8.strHash);
							}
						}
					}
					catch
					{
						m_WriteLine("Bad argument");
					}
				}
				else if (line.StartsWith("fileinfo "))
				{
					if (m_FilesList == null)
					{
						m_WriteLine("Send 'files' command before");
						continue;
					}
					if (m_FilesList.Count <= 0)
					{
						continue;
					}
					try
					{
						int num6 = int.Parse(line.Substring(9));
						if (num6 <= m_FilesList.Count)
						{
							InterfaceFile file = (InterfaceFile)m_FilesList.GetByIndex(num6);
							m_DisplayFileInfo(file);
						}
					}
					catch
					{
						m_WriteLine("Bad argument");
					}
				}
				else if (line.StartsWith("filenames "))
				{
					if (m_FilesList == null)
					{
						m_WriteLine("Send 'files' command before");
						continue;
					}
					if (m_FilesList.Count <= 0)
					{
						continue;
					}
					try
					{
						int num7 = int.Parse(line.Substring(10));
						if (num7 <= m_FilesList.Count)
						{
							InterfaceFile file2 = (InterfaceFile)m_FilesList.GetByIndex(num7);
							m_DisplayFileNames(file2);
						}
					}
					catch
					{
						m_WriteLine("Bad argument");
					}
				}
				else if (line.StartsWith("filecomments "))
				{
					if (m_FilesList == null)
					{
						m_WriteLine("Send 'files' command before");
						continue;
					}
					if (m_FilesList.Count <= 0)
					{
						continue;
					}
					try
					{
						int num8 = int.Parse(line.Substring(13));
						if (num8 <= m_FilesList.Count)
						{
							InterfaceFile file3 = (InterfaceFile)m_FilesList.GetByIndex(num8);
							m_DisplayFileComments(file3);
						}
					}
					catch
					{
						m_WriteLine("Bad argument");
					}
				}
				else if (line == "uploads")
				{
					m_DisplayUploads();
				}
				else if (line == "status")
				{
					m_DisplayStatus();
				}
				else if (line.Length > 9 && line.Substring(0, 8) == "setpass ")
				{
					string text6 = line.Substring(8);
					if (text6.Length == 0)
					{
						m_WriteLine("Password not specified");
						continue;
					}
					pref = krnGateway.GetConfig();
					pref.RemoteControlPassword = text6;
					krnGateway.SetConfig(pref);
					m_WriteLine("New password: " + text6);
				}
				else if (line.StartsWith("ed2k"))
				{
					krnGateway.DownloadElink(line, stopped: false);
				}
				else if (line.StartsWith("search ") && line.Length > 8)
				{
					GlobalStatus globalStatus = krnGateway.GetGlobalStatus();
					if (globalStatus.ServerName == CKernel.Globalization["SRV_DISCONNECTED"])
					{
						m_WriteLine("You are not connected. Connect to a server first.");
						continue;
					}
					m_SearchList = new SortedList();
					string text7 = line.Substring(7);
					m_connecting = false;
					krnGateway.Search(m_SearchCount, text7, matchAnyWords: false, "", 0u, 0u, 0u, "");
					m_SearchCount++;
					m_WriteLine("Searching for " + text7 + ". Use displaysearch command to view the search results");
				}
				else if (line.StartsWith("displaysearch"))
				{
					if (line == "displaysearch")
					{
						m_DisplaySearchList(20);
						continue;
					}
					Regex regex = new Regex("displaysearch\\s?(?<paging>\\d+)?\\s?(?<sort>size|availability)?\\s?(?<sortorder>desc|asc)?$", RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
					Match match = regex.Match(line);
					if (match.Success)
					{
						int num9 = 20;
						string text8 = "avaibility";
						string text9 = "desc";
						try
						{
							num9 = int.Parse(match.Result("${paging}"));
						}
						catch
						{
							num9 = 20;
						}
						text8 = match.Result("${sort}");
						text9 = match.Result("${sortorder}");
						m_SortSearchList(text8, text9);
						m_DisplaySearchList(num9);
					}
					else
					{
						m_WriteLine("Bad argument");
					}
				}
				else if (line.StartsWith("download ") && line.Length > 9)
				{
					if (m_SearchList != null && m_SearchList.Count != 0)
					{
						try
						{
							int index = int.Parse(line.Substring(9));
							krnGateway.DownloadFile((InterfaceSearchedFile)m_SearchList.GetByIndex(index), m_SearchCount);
						}
						catch
						{
							m_WriteLine("Bad value, must a integer");
						}
					}
				}
				else if (line.StartsWith("servers"))
				{
					m_ServerList = krnGateway.GetServerList();
					if (line.Length == 7)
					{
						m_DisplayServerList(20);
						continue;
					}
					try
					{
						int lines = int.Parse(line.Substring(9));
						m_DisplayServerList(lines);
					}
					catch
					{
						m_WriteLine("Bad argument");
					}
				}
				else if (line.StartsWith("setconfig"))
				{
					switch (line)
					{
					case "setconfig/?":
					case "setconfig /?":
					case "setconfig help":
					case "setconfig -h":
						m_SetConfigHelp();
						break;
					default:
						m_SetConfig(line);
						break;
					}
				}
				else if (line == "config")
				{
					m_DisplayConfig();
				}
				else if (line.StartsWith("priority"))
				{
					m_SetPriority(line);
				}
				else
				{
					m_WriteLine("Unknown command or bad argument: " + line);
				}
			}
			return false;
		}

		private void m_WriteLine()
		{
			m_WriteLine("");
		}

		private void m_WriteLine(string line)
		{
			try
			{
				byte[] bytes = Encoding.Default.GetBytes(line + "\r\n");
				m_OutStream.Write(bytes, 0, bytes.Length);
			}
			catch
			{
				DisconnectSession();
				m_closing = true;
			}
		}

		private string m_ColorString(string words, string color)
		{
			if (m_IsLocal)
			{
				return words;
			}
			string text = "";
			char c = Encoding.ASCII.GetChars(new byte[1] { 27 }, 0, 1)[0];
			text += c;
			return text + "[" + color + words + c + "[0m";
		}

		private void m_WriteLineColor(string line, string color)
		{
			if (m_IsLocal)
			{
				m_WriteLine(line);
			}
			else
			{
				m_WriteColor(line + "\r\n", color);
			}
		}

		private void m_WriteColor(string line, string color)
		{
			if (m_IsLocal)
			{
				m_Write(line);
				return;
			}
			try
			{
				m_OutStream.WriteByte(27);
				byte[] bytes = Encoding.Default.GetBytes("[" + color + line);
				m_OutStream.Write(bytes, 0, bytes.Length);
				m_OutStream.WriteByte(27);
				byte[] bytes2 = Encoding.Default.GetBytes("[0m");
				m_OutStream.Write(bytes2, 0, bytes2.Length);
			}
			catch
			{
				DisconnectSession();
				m_closing = true;
			}
		}

		private void m_Write(string line)
		{
			try
			{
				byte[] bytes = Encoding.Default.GetBytes(line);
				m_OutStream.Write(bytes, 0, bytes.Length);
			}
			catch
			{
				DisconnectSession();
				m_closing = true;
			}
		}

		private string m_ReadLine()
		{
			try
			{
				StreamReader streamReader = new StreamReader(m_InStream, Encoding.Default);
				return streamReader.ReadLine();
			}
			catch
			{
				DisconnectSession();
				m_closing = true;
				return "";
			}
		}

		public void m_OnLogMessage(Constants.Log importance, string strMsg)
		{
			if (strMsg != null && strMsg.Length != 0)
			{
				if (m_paging)
				{
					m_LogMessage.Add(strMsg);
					return;
				}
				m_WriteLineColor("\r\n" + DateTime.Now.ToShortTimeString() + ": " + strMsg, "36m");
				m_DisplayPrompt();
			}
		}

		private void m_OnModifiedSearched(InterfaceSearchedFile file, int searchID)
		{
			if (m_SearchList != null)
			{
				FileSorterHelper fileSorterHelper = new FileSorterHelper();
				fileSorterHelper.hash = file.strFileHash;
				fileSorterHelper.name = file.Name;
				fileSorterHelper.size = file.Size;
				fileSorterHelper.availability = file.Avaibility;
				if (m_SearchList.Contains(fileSorterHelper))
				{
					InterfaceSearchedFile interfaceSearchedFile = (InterfaceSearchedFile)m_SearchList[fileSorterHelper];
					interfaceSearchedFile.Avaibility = file.Avaibility + interfaceSearchedFile.Avaibility;
					fileSorterHelper.availability = interfaceSearchedFile.Avaibility;
				}
			}
		}

		private void m_OnNewSearched(InterfaceSearchedFile file, int searchID)
		{
			if (m_SearchList == null)
			{
				return;
			}
			FileSorterHelper fileSorterHelper = new FileSorterHelper();
			fileSorterHelper.hash = file.strFileHash;
			fileSorterHelper.name = file.Name;
			fileSorterHelper.size = file.Size;
			fileSorterHelper.availability = file.Avaibility;
			try
			{
				if (m_SearchList.Contains(fileSorterHelper))
				{
					InterfaceSearchedFile interfaceSearchedFile = (InterfaceSearchedFile)m_SearchList[fileSorterHelper];
					interfaceSearchedFile.Avaibility = file.Avaibility + interfaceSearchedFile.Avaibility;
					fileSorterHelper.availability = interfaceSearchedFile.Avaibility;
				}
				if (!m_lock)
				{
					m_SearchList.Add(fileSorterHelper, file);
				}
			}
			catch (Exception)
			{
			}
		}

		private void m_OnEndSearch(int searchID)
		{
			if (m_connecting)
			{
				m_connecting = false;
				return;
			}
			m_WriteLine("");
			m_WriteLine("Search completed, to view the results use the command: ");
			m_WriteLine("displaysearch [<n>] [size|availability] [asc|desc]: display the search reaults, 'n' results are displayed");
		}

		private void m_DisplayConfig()
		{
			pref = krnGateway.GetConfig();
			m_WriteLine();
			m_WriteLine(m_ColorString("lphant config", "32m"));
			m_WriteLine(m_ColorString("AutoReconnect : ", "32m") + pref.Autoreconect);
			m_WriteLine(m_ColorString("DownloadServerMet : ", "32m") + pref.DownloadServerMet);
			m_WriteLine(m_ColorString("EnableWebCache : ", "32m") + pref.EnableWebCache);
			m_WriteLine(m_ColorString("ICHEnabled : ", "32m") + pref.ICHEnabled);
			m_WriteLine(m_ColorString("IPFilterEnabled : ", "32m") + pref.IPFilterEnabled);
			m_WriteLine(m_ColorString("IsHighID : ", "32m") + pref.IsHighID);
			m_WriteLine(m_ColorString("Language : ", "32m") + pref.Language.ToString());
			m_WriteLine(m_ColorString("maxConnexions : ", "32m") + pref.maxConnexions);
			m_WriteLine(m_ColorString("maxDownloadRate : ", "32m") + pref.maxDownloadRate);
			m_WriteLine(m_ColorString("maxServerFails : ", "32m") + pref.maxServerFails);
			m_WriteLine(m_ColorString("MaxSourcesPerFile : ", "32m") + pref.maxSources);
			m_WriteLine(m_ColorString("maxUploadRate : ", "32m") + pref.maxUploadRate);
			m_WriteLine(m_ColorString("OSigEnabled : ", "32m") + pref.OSigEnabled);
			m_WriteLine(m_ColorString("QueueLength : ", "32m") + pref.queueLength);
			m_WriteLine(m_ColorString("RemoteControlEnabled : ", "32m") + pref.RemoteControlEnabled);
			m_WriteLine(m_ColorString("RemoteControlPassword : ", "32m") + pref.RemoteControlPassword.ToString());
			m_WriteLine(m_ColorString("RemoteControlPort : ", "32m") + pref.RemoteControlPort);
			m_WriteLine(m_ColorString("ServerMetUri : ", "32m") + pref.ServerMetUri.ToString());
			m_WriteLine(m_ColorString("SharedFolders (the first folder is the incoming folder, '+' means recurse subfolders) : ", "32m") + ((pref.sharedFolders == null) ? "" : string.Join(";", pref.sharedFolders)));
			m_WriteLine(m_ColorString("StartNextStoppedFile : ", "32m") + pref.StartNextStoppedFile);
			m_WriteLine(m_ColorString("TCPPort : ", "32m") + pref.TCPPort);
			m_WriteLine(m_ColorString("TempFolders (new files will be added to the first folder) : ", "32m") + ((pref.TempFolders == null) ? "" : string.Join(",", pref.TempFolders)));
			m_WriteLine(m_ColorString("UDPPort : ", "32m") + pref.UDPPort);
			m_WriteLine(m_ColorString("UseeMuleProtocol : ", "32m") + pref.UseeMuleProtocol);
			m_WriteLine(m_ColorString("UserID : ", "32m") + pref.UserID);
			m_WriteLine(m_ColorString("UserName : ", "32m") + pref.UserName.ToString());
			m_WriteLine(m_ColorString("WebCacheName : ", "32m") + pref.WebCacheName.ToString());
			m_WriteLine(m_ColorString("TelnetInterfaceEnabled : ", "32m") + pref.TelnetInterfaceEnabled);
			m_WriteLine(m_ColorString("TelnetInterfacePort : ", "32m") + pref.TelnetInterfacePort);
			m_WriteLine(m_ColorString("WebCachePort : ", "32m") + pref.WebCachePort);
			m_WriteLine(m_ColorString("WebInterfaceEnabled : ", "32m") + pref.WebInterfaceEnabled);
		}

		private void m_DisplayPrompt()
		{
			if (!m_closing)
			{
				m_WriteColor("lphant> ", "1m");
			}
		}

		private void m_DisplayUploads()
		{
			InterfaceClient[] uploadingSources = krnGateway.GetUploadingSources();
			if (uploadingSources.Length == 0)
			{
				m_WriteLine("No uploads right now.");
				return;
			}
			string color = "1m";
			m_WriteLineColor("+------------------+---------------------------------+------------+-----------+", color);
			m_WriteLineColor("| User name        | File Name                       |   uploaded |     Speed |", color);
			m_WriteLineColor("+------------------+---------------------------------+------------+-----------+", color);
			InterfaceClient[] array = uploadingSources;
			foreach (InterfaceClient interfaceClient in array)
			{
				m_WriteColor("|", color);
				string text = ((interfaceClient.Name.Length <= 18) ? interfaceClient.Name : interfaceClient.Name.Substring(0, 18));
				text = text.PadRight(18, ' ');
				m_Write(text);
				m_WriteColor("| ", color);
				text = ((interfaceClient.UpFileName.Length <= 32) ? interfaceClient.UpFileName : interfaceClient.UpFileName.Substring(0, 32));
				text = text.PadRight(32, ' ');
				m_Write(text);
				m_WriteColor("| ", color);
				text = SizeToString(interfaceClient.UploadedBytes);
				m_Write(text.PadLeft(10, ' '));
				m_WriteColor(" |", color);
				text = (interfaceClient.UploadSpeed + "KB/s").PadLeft(11, ' ');
				m_Write(text);
				m_WriteLineColor("|", color);
			}
		}

		private void m_DisplayFilesList(int lines, string cmd)
		{
			if (m_closing)
			{
				return;
			}
			if (m_FilesList.Count == 0)
			{
				m_WriteLine("No files to download yet.");
			}
			else
			{
				if (line.StartsWith("connect"))
				{
					return;
				}
				uint num = 0u;
				m_SetPaging();
				m_WriteLine();
				lock (m_FilesList.SyncRoot)
				{
					bool flag = cmd.IndexOf("/L") >= 0 || cmd.IndexOf("/D") >= 0;
					string color = "1m";
					if (!flag)
					{
						m_WriteLineColor("+----------------------------------+----------+------+------------+-----------+", color);
						m_WriteLineColor("| n - File Name                    |      size|    % |    Sources |     Speed |", color);
						m_WriteLineColor("+----------------------------------+----------+------+------------+-----------+", color);
					}
					foreach (InterfaceFile value in m_FilesList.Values)
					{
						bool flag2 = true;
						if (cmd.IndexOf("/started") >= 0 && value.Status == 2)
						{
							flag2 = false;
						}
						if (cmd.IndexOf("/stopped") >= 0 && value.Status == 0)
						{
							flag2 = false;
						}
						string text = "";
						if (cmd.IndexOf("/L") >= 0)
						{
							text = "\r\n";
						}
						if (flag2)
						{
							if (!flag)
							{
								m_WriteColor("|", color);
								string text2 = num.ToString();
								if (text2.Length < 2)
								{
									text2 = " " + text2 + " ";
								}
								else if (text2.Length < 3)
								{
									text2 += " ";
								}
								m_Write(text2);
								if (value.Status == 2 || value.Status == 1)
								{
									m_WriteColor("# ", "1;31m");
								}
								else
								{
									m_WriteColor("> ", "1;32m");
								}
								text2 = ((value.Name.Length <= 29) ? value.Name : value.Name.Substring(0, 29));
								text2 = text2.PadRight(29, ' ');
								m_Write(text2);
								m_WriteColor("| ", color);
								text2 = SizeToString(value.Size);
								m_Write(text2.PadLeft(9, ' '));
								m_WriteColor("| ", color);
								text2 = (byte)(value.PercentCompleted * 100m) + "%";
								m_Write(text2.PadLeft(4, ' '));
								m_WriteColor(" |", color);
								text2 = value.nTransferringSources + "/" + value.nValidSources + "/" + value.nSources;
								m_Write(text2.PadLeft(11, ' '));
								m_WriteColor(" |", color);
								text2 = (value.DownSpeed + "KB/s").PadLeft(11, ' ');
								m_Write(text2);
								m_WriteLineColor("|", color);
							}
							else
							{
								m_WriteLine(m_ColorString(num + " - ", "1;31m") + value.Name);
								m_WriteLine((byte)(value.PercentCompleted * 100m) + "%" + text + m_ColorString(" Size:", "32m") + SizeToString(value.Size) + text + m_ColorString(" Trans:", "32m") + SizeToString(value.BytesDownloaded) + text + m_ColorString(" Remaining:", "32m") + SizeToString(value.RemainingBytes) + text + m_ColorString(" Sources:", "32m") + value.nTransferringSources + "/" + value.nValidSources + "/" + value.nSources + text + m_ColorString(" state=", "32m") + value.Status + text + m_ColorString(" prio=", "32m") + value.DownloadPriority.ToString() + text + m_ColorString(" speed=", "32m") + value.DownSpeed + text);
							}
						}
						num++;
						if (lines > 0 && num % lines == 0)
						{
							m_WriteLine("Press Enter");
							m_ReadLine();
						}
					}
				}
				m_UnsetPaging();
			}
		}

		private void m_DisplaySharedFilesList(int lines)
		{
			if (m_closing)
			{
				return;
			}
			if (m_SharedFilesList.Count == 0)
			{
				m_WriteLine("There is no shared files yet.");
				return;
			}
			string color = "1m";
			uint num = 0u;
			m_WriteLineColor("+---------------------------------------+-----------+--------------+----------+", color);
			m_WriteLineColor("| n - File Name                         | Sources   | Status       | Speed    |", color);
			m_WriteLineColor("+---------------------------------------+-----------+--------------+----------+", color);
			lock (m_SharedFilesList.SyncRoot)
			{
				foreach (InterfaceFile value in m_SharedFilesList.Values)
				{
					string text = num + " " + value.Name;
					text = ((text.Length > 37) ? text.Substring(0, 37) : text);
					string text2 = text.PadRight(37, ' ');
					num++;
					text = value.nTransferringSources + "/" + value.nValidSources;
					text = ((text.Length > 9) ? text.Substring(0, 9) : text);
					string text3 = text.PadLeft(9, ' ');
					text = value.Status.ToString();
					text = ((text.Length > 12) ? text.Substring(0, 12) : text);
					string text4 = text.PadRight(12, ' ');
					text = value.DownSpeed.ToString();
					text = ((text.Length > 8) ? text.Substring(0, 8) : text);
					string text5 = text.PadLeft(8, ' ');
					m_WriteColor("| ", color);
					m_Write(text2);
					m_WriteColor(" | ", color);
					m_Write(text3);
					m_WriteColor(" | ", color);
					m_Write(text4);
					m_WriteColor(" | ", color);
					m_Write(text5);
					m_WriteLineColor(" |", color);
				}
			}
		}

		private void m_DisplaySearchList(int lines)
		{
			if (m_closing)
			{
				return;
			}
			if (m_SearchList == null || m_SearchList.Count == 0)
			{
				m_WriteLine("No results to display (" + ((m_SearchList == null) ? "null" : "count = 0") + ").");
			}
			string color = "1m";
			uint num = 0u;
			m_WriteLineColor("+---------------------------------------+---------+----------------+----------+", color);
			m_WriteLineColor("| n - File Name                         | Sources | Size           | Complete |", color);
			m_WriteLineColor("+---------------------------------------+---------+----------------+----------+", color);
			foreach (InterfaceSearchedFile value in m_SearchList.Values)
			{
				string text = num + " " + value.Name;
				num++;
				text = ((text.Length > 37) ? text.Substring(0, 37) : text);
				string text2 = text.PadRight(37, ' ');
				text = value.Avaibility.ToString();
				text = ((text.Length > 7) ? text.Substring(0, 7) : text);
				string text3 = text.PadLeft(7, ' ');
				text = value.Size.ToString();
				text = ((text.Length > 14) ? text.Substring(0, 14) : text);
				string text4 = text.PadLeft(14, ' ');
				text = value.Completed.ToString();
				text = ((text.Length > 8) ? text.Substring(0, 8) : text);
				string text5 = text.PadRight(8, ' ');
				m_WriteColor("| ", color);
				m_Write(text2);
				m_WriteColor(" | ", color);
				m_Write(text3);
				m_WriteColor(" | ", color);
				m_Write(text4);
				m_WriteColor(" | ", color);
				m_Write(text5);
				m_WriteLineColor(" |", color);
			}
		}

		private void m_DisplayServerList(int lines)
		{
			if (m_closing)
			{
				return;
			}
			if (m_ServerList.Length == 0)
			{
				m_WriteLine("The server list is empty.");
				return;
			}
			string color = "1m";
			uint num = 0u;
			m_WriteLineColor("+------------------------------------+------------+----------------+----------+", color);
			m_WriteLineColor("| n - Server Name                    | Users      | Files          | Priority |", color);
			m_WriteLineColor("+------------------------------------+------------+----------------+----------+", color);
			InterfaceServer[] serverList = m_ServerList;
			foreach (InterfaceServer interfaceServer in serverList)
			{
				string text = num.ToString() + " " + interfaceServer.Name + ":" + interfaceServer.Port;
				num++;
				text = ((text.Length > 34) ? text.Substring(0, 34) : text);
				string text2 = text.PadRight(34, ' ');
				text = interfaceServer.Users.ToString();
				text = ((text.Length > 10) ? text.Substring(0, 10) : text);
				string text3 = text.PadLeft(10, ' ');
				text = interfaceServer.Files.ToString();
				text = ((text.Length > 14) ? text.Substring(0, 14) : text);
				string text4 = text.PadLeft(14, ' ');
				text = interfaceServer.Priority.ToString();
				text = ((text.Length > 8) ? text.Substring(0, 8) : text);
				string text5 = text.PadRight(8, ' ');
				m_WriteColor("| ", color);
				m_Write(text2);
				m_WriteColor(" | ", color);
				m_Write(text3);
				m_WriteColor(" | ", color);
				m_Write(text4);
				m_WriteColor(" | ", color);
				m_Write(text5);
				m_WriteLineColor(" |", color);
			}
		}

		private void m_DisplayStatus()
		{
			GlobalStatus globalStatus = krnGateway.GetGlobalStatus();
			m_WriteLine();
			m_WriteLine(m_ColorString("Connected to: ", "32m") + globalStatus.ServerName + " (Files: " + globalStatus.ServerFiles + " Users: " + globalStatus.ServerUsers + ")");
			m_WriteLine(m_ColorString("HighID: ", "32m") + globalStatus.IsHighID);
			m_WriteLine(m_ColorString("Downloaded:", "32m") + SizeToString(globalStatus.SessionDownload) + "(Webcache: " + SizeToString(globalStatus.SessionDownloadWebCache) + ")");
			m_WriteLine(m_ColorString("Uploaded:", "32m") + SizeToString(globalStatus.SessionUpload));
			m_WriteLine(m_ColorString("Avg. Down speed:", "32m") + globalStatus.AvgDownSpeed);
			m_WriteLine(m_ColorString("Download Speed:", "32m") + globalStatus.DowloadSpeed);
			m_WriteLine(m_ColorString("Upload Speed:", "32m") + globalStatus.UploadSpeed);
			m_WriteLine(m_ColorString("Connections:", "32m") + globalStatus.ActiveConnections);
		}

		private void m_SetPriority(string line)
		{
			if (line.StartsWith("priority files "))
			{
				try
				{
					byte b = byte.Parse(line.Substring(15, 1));
					if (b > 3 && b != 5)
					{
						throw new ApplicationException("Too high priority");
					}
					byte index = byte.Parse(line.Substring(17));
					InterfaceFile interfaceFile = (InterfaceFile)m_FilesList.GetByIndex(index);
					krnGateway.SetFileDownloadPrioriry(interfaceFile.strHash, (Constants.Priority)b);
					return;
				}
				catch (ApplicationException ex)
				{
					m_WriteLine(ex.Message);
					m_WriteLine("Bad argument, execute command 'files' before");
					return;
				}
			}
			if (line.StartsWith("priority shared "))
			{
				try
				{
					byte b2 = byte.Parse(line.Substring(16, 1));
					if (b2 > 5)
					{
						throw new ApplicationException("Too high priority");
					}
					byte index2 = byte.Parse(line.Substring(18));
					InterfaceFile interfaceFile2 = (InterfaceFile)m_FilesList.GetByIndex(index2);
					krnGateway.SetFileUploadPrioriry(interfaceFile2.strHash, (Constants.Priority)b2);
					return;
				}
				catch (ApplicationException ex2)
				{
					m_WriteLine(ex2.Message);
					m_WriteLine("Bad argument or priority too high, execute command 'shared' before");
					return;
				}
			}
			if (line.StartsWith("priority servers "))
			{
				try
				{
					byte b3 = byte.Parse(line.Substring(17, 1));
					if (b3 > 2)
					{
						throw new ApplicationException("Too high priority");
					}
					byte b4 = byte.Parse(line.Substring(19));
					InterfaceServer interfaceServer = m_ServerList[b4];
					krnGateway.SetServerPriority(interfaceServer.ID, interfaceServer.Port, (Constants.ServerPriority)b3);
					return;
				}
				catch (ApplicationException ex3)
				{
					m_WriteLine(ex3.Message);
					m_WriteLine("Bad argument or priority too high, execute command 'servers' before");
					return;
				}
			}
			m_WriteLine("Bad argument");
		}

		private void m_SetConfig(string conf)
		{
			Regex regex = new Regex("setconfig\\s(?<param>\\w+)\\s(?<value>.+)$", RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
			Match match = regex.Match(conf);
			pref = krnGateway.GetConfig();
			if (match.Success)
			{
				string text = match.Result("${param}");
				string text2 = match.Result("${value}");
				switch (text)
				{
				case "MaxConnections":
				case "RemoteControlPort":
				case "MaxSourcesPerFile":
				case "queueLength":
					try
					{
						int num3 = int.Parse(text2);
						switch (text)
						{
						case "MaxConnections":
							pref.maxConnexions = num3;
							break;
						case "RemoteControlPort":
							pref.RemoteControlPort = num3;
							break;
						case "MaxSourcesPerFile":
							pref.maxSources = num3;
							break;
						case "QueueLength":
							pref.queueLength = num3;
							break;
						}
					}
					catch
					{
						m_WriteLine(text + " must be an integer");
					}
					break;
				case "MaxServerFails":
				case "UDPPort":
				case "TCPPort":
				case "TelnetInterfacePort":
				case "WebCachePort":
					try
					{
						ushort num2 = ushort.Parse(text2);
						switch (text)
						{
						case "MaxServerFails":
							pref.maxServerFails = (short)num2;
							break;
						case "UDPPort":
							pref.UDPPort = num2;
							break;
						case "TCPPort":
							pref.TCPPort = num2;
							break;
						case "TelnetInterfacePort":
							pref.TelnetInterfacePort = num2;
							break;
						case "WebCachePort":
							pref.WebCachePort = num2;
							break;
						}
					}
					catch
					{
						m_WriteLine(text + " must be an ushort");
					}
					break;
				case "UserName":
				case "ServerMetUri":
				case "WebCacheProxy":
				case "Language":
					switch (text)
					{
					case "UserName":
						pref.UserName = text2;
						break;
					case "ServerMetUri":
						pref.ServerMetUri = text2;
						break;
					case "WebCacheProxy":
						pref.WebCacheName = text2;
						break;
					case "Language":
						pref.Language = text2;
						break;
					}
					break;
				case "MaxUploadRate":
				case "MaxDownloadRate":
					try
					{
						float num = float.Parse(text2);
						if (text == "MaxUploadRate")
						{
							pref.maxUploadRate = num;
						}
						else if (text == "MaxDownloadRate")
						{
							pref.maxDownloadRate = num;
						}
					}
					catch
					{
						m_WriteLine(text + " must be a float");
					}
					break;
				case "AutoExtendSearch":
				case "AutoReconnect":
				case "ICHEnabled":
				case "RemoteControlEnabled":
				case "DownloadServerMet":
				case "OSigEnabled":
				case "IPFilterEnabled":
				case "StartNextStoppedFile":
				case "WebInterfaceEnabled":
				case "TelnetInterfaceEnabled":
				case "EnableWebCache":
					try
					{
						bool flag = bool.Parse(text2);
						switch (text)
						{
						case "AutoExtendSearch":
							pref.autoextendSearch = flag;
							break;
						case "AutoReconnect":
							pref.Autoreconect = flag;
							break;
						case "ICHEnabled":
							pref.ICHEnabled = flag;
							break;
						case "RemoteControlEnabled":
							pref.RemoteControlEnabled = flag;
							break;
						case "DownloadServerMet":
							pref.DownloadServerMet = flag;
							break;
						case "OSigEnabled":
							pref.OSigEnabled = flag;
							break;
						case "IPFilterEnabled":
							pref.IPFilterEnabled = flag;
							break;
						case "StartNextStoppedFile":
							pref.StartNextStoppedFile = flag;
							break;
						case "TelnetInterfaceEnabled":
							pref.TelnetInterfaceEnabled = flag;
							break;
						case "WebInterfaceEnabled":
							pref.WebInterfaceEnabled = flag;
							break;
						case "EnableWebCache":
							pref.EnableWebCache = flag;
							break;
						}
					}
					catch
					{
						m_WriteLine(text + " must be a boolean");
					}
					break;
				case "SharedFolders":
				{
					string[] sharedFolders = text2.Split(new char[1] { ';' });
					pref.sharedFolders = sharedFolders;
					break;
				}
				case "TempFolders":
				{
					string[] tempFolders = text2.Split(new char[1] { ';' });
					pref.TempFolders = tempFolders;
					break;
				}
				default:
					m_WriteLine("Bad argument");
					break;
				}
			}
			else
			{
				m_WriteLine("Bad argument");
			}
			krnGateway.SetConfig(pref);
		}

		private void m_SetConfigHelp()
		{
			m_WriteLine("setconfig help");
			m_WriteLine("seconfig /? : this help");
			m_WriteLine("setconfig <parameter> <value>[:string|int|true|false]");
		}

		private void m_DisplayClients(InterfaceClient[] clients, int lines, bool filterDownloading)
		{
			if (m_closing)
			{
				return;
			}
			if (clients.Length == 0)
			{
				m_WriteLine("No clients right now.");
				return;
			}
			string color = "1m";
			uint num = 0u;
			m_WriteLineColor("+----------------------------------------------------+-----------+------------+", color);
			m_WriteLineColor("| n - Name                                           | Queue pos | State      |", color);
			m_WriteLineColor("+----------------------------------------------------+-----------+------------+", color);
			foreach (InterfaceClient interfaceClient in clients)
			{
				if (!filterDownloading || interfaceClient.DownloadState == 1)
				{
					string text = num + " " + interfaceClient.Name;
					text = ((text.Length > 50) ? text.Substring(0, 50) : text);
					string text2 = text.PadRight(50, ' ');
					num++;
					text = interfaceClient.DownQR.ToString();
					text = ((text.Length > 9) ? text.Substring(0, 9) : text);
					string text3 = text.PadLeft(9, ' ');
					text = interfaceClient.DownloadState.ToString();
					text = ((text.Length > 10) ? text.Substring(0, 10) : text);
					string text4 = text.PadLeft(10, ' ');
					m_WriteColor("| ", color);
					m_Write(text2);
					m_WriteColor(" | ", color);
					m_Write(text3);
					m_WriteColor(" | ", color);
					m_Write(text4);
					m_WriteLineColor(" |", color);
				}
			}
		}

		private void m_DisplayFileInfo(InterfaceFile file)
		{
			file = krnGateway.GetDownloadFile(file.strHash);
			FileStatistics fileStatistics = krnGateway.GetFileStatistics(file.strHash);
			m_WriteLineColor("File info :", "32m");
			m_WriteLine(m_ColorString("Name : ", "32m") + file.Name.ToString());
			m_WriteLine(m_ColorString("CompleteName : ", "32m") + file.CompleteName.ToString());
			m_WriteLine(m_ColorString("Category : ", "32m") + file.Category.ToString());
			m_WriteLine(m_ColorString("DownloadPriority : ", "32m") + file.DownloadPriority);
			m_WriteLine(m_ColorString("DownSpeed : ", "32m") + file.DownSpeed);
			m_WriteLine(m_ColorString("MaxSources : ", "32m") + file.MaxSources);
			m_WriteLine(m_ColorString("nSources : ", "32m") + file.nSources);
			m_WriteLine(m_ColorString("nTransferringSources : ", "32m") + file.nTransferringSources);
			m_WriteLine(m_ColorString("PercentCompleted : ", "32m") + (byte)(file.PercentCompleted * 100m));
			m_WriteLine(m_ColorString("RemainingBytes : ", "32m") + SizeToString(file.RemainingBytes));
			m_WriteLine(m_ColorString("Size : ", "32m") + SizeToString(file.Size));
			m_WriteLine(m_ColorString("Status : ", "32m") + file.Status);
			m_WriteLine(m_ColorString("Hash : ", "32m") + file.strHash.ToString());
			m_WriteLine(m_ColorString("UploadPriority : ", "32m") + file.UploadPriority);
			m_WriteLine(m_ColorString("ChunkStatus (# complete, O available, X unavailable: ", "32m"));
			for (int i = 0; i < file.ChunksStatus.Length; i++)
			{
				if (file.ChunksStatus[i] == 3)
				{
					m_WriteColor("#", "1m");
				}
				else if (file.ChunksAvaibility != null && file.ChunksAvaibility.Length >= i && file.ChunksAvaibility[i] > 0)
				{
					m_WriteColor("O", "34m");
				}
				else
				{
					m_WriteColor("X", "1;31m");
				}
			}
			m_WriteLine();
			m_WriteLine();
			m_WriteLine(m_ColorString("Statistic :", "32m"));
			m_WriteLine(m_ColorString("AvgDownSpeed : ", "32m") + fileStatistics.AvgDownSpeed);
			m_WriteLine(m_ColorString("AvgUpSpeed : ", "32m") + fileStatistics.AvgUpSpeed);
			m_WriteLine(m_ColorString("CompletedTime : ", "32m") + ((fileStatistics.CompletedTime > DateTime.MinValue) ? fileStatistics.CompletedTime.ToString() : "Not completed"));
			m_WriteLine(m_ColorString("SessionDownload : ", "32m") + SizeToString(fileStatistics.SessionDownload));
			m_WriteLine(m_ColorString("SessionDownloadWebCache : ", "32m") + SizeToString(fileStatistics.SessionDownloadWebCache));
			m_WriteLine(m_ColorString("SessionRequests : ", "32m") + fileStatistics.SessionRequests);
			m_WriteLine(m_ColorString("SessionUpload : ", "32m") + SizeToString(fileStatistics.SessionUpload));
		}

		private void m_DisplayFileComments(InterfaceFile file)
		{
			InterfaceComment[] comments = krnGateway.GetComments(file.strHash);
			m_WriteLineColor("Comments for file " + file.Name + ":", "32m");
			if (comments == null || comments.Length == 0)
			{
				m_WriteLine("None");
				return;
			}
			m_WriteLine();
			InterfaceComment[] array = comments;
			foreach (InterfaceComment interfaceComment in array)
			{
				m_WriteLine(interfaceComment.ClientName + ": " + interfaceComment.Comment);
			}
		}

		private void m_DisplayFileNames(InterfaceFile file)
		{
			InterfaceFileNames[] fileNamesList = krnGateway.GetFileNamesList(file.strHash);
			m_WriteLineColor("Names for file " + file.Name + ":", "32m");
			if (fileNamesList == null || fileNamesList.Length == 0)
			{
				m_WriteLine("None");
				return;
			}
			m_WriteLine();
			InterfaceFileNames[] array = fileNamesList;
			foreach (InterfaceFileNames interfaceFileNames in array)
			{
				m_WriteLine(interfaceFileNames.nClients + " sources: " + interfaceFileNames.FileName);
			}
		}

		private void m_DisplayHelp()
		{
			m_WriteLine();
			m_WriteLine(m_ColorString("lphant help", "32m"));
			m_WriteLine();
			m_WriteLine(m_ColorString("cancel <n> : ", "32m") + "cancel a specific file, 'n' is the index");
			m_WriteLine(m_ColorString("config : ", "32m") + "display the current config");
			m_WriteLine(m_ColorString("connect [<n>] : ", "32m") + "connect to a server,'n' is the index");
			m_WriteLine(m_ColorString("download <n> : ", "32m") + "download a file after a search, 'n' is the index");
			m_WriteLine(m_ColorString("displaysearch [<n>] [size|availability] [asc|desc]:", "32m") + " display the search, 'n' results are displayed");
			m_WriteLine(m_ColorString("ed2k://|file|<name>|<size>|<hash>|/ : ", "32m") + "download an eLink");
			m_WriteLine(m_ColorString("exit or quit or bye or close : ", "32m") + "exit lphant");
			m_WriteLine(m_ColorString("fileinfo <n> : ", "32m") + "display file information, 'n' is the index");
			m_WriteLine(m_ColorString("filecomments <n> : ", "32m") + "display file comments, 'n' is the index");
			m_WriteLine(m_ColorString("filenames <n> : ", "32m") + "display file names, 'n' is the index");
			m_WriteLine(m_ColorString("files [/started] [/stopped] [/L] [/D]: ", "32m") + "display downloads");
			m_WriteLine(m_ColorString("help : ", "32m") + "this help");
			m_WriteLine(m_ColorString("priority <servers|files|shared> <0|1|2|3|4|5> <n> : ", "32m") + "set a new priority at index 'n'");
			m_WriteLine(m_ColorString("resume [<n>]|[/all] : ", "32m") + "resume a specific file, 'n' is the index, or resume all files");
			m_WriteLine(m_ColorString("servers [<n>] : ", "32m") + "display the servers list, 'n' results are displayed");
			m_WriteLine(m_ColorString("status : ", "32m") + "display lphant status (id, speed,...)");
			m_WriteLine(m_ColorString("search <file name> : ", "32m") + "search for a file");
			m_WriteLine(m_ColorString("setpass <password> : ", "32m") + "set a new password to remote");
			m_WriteLine(m_ColorString("setconfig <parameter> <value> : ", "32m") + "set a new parameter");
			m_WriteLine(m_ColorString("sources <n> [/D]: ", "32m") + "display sources for a specific file, 'n' is the index, /D show only downloading sources");
			m_WriteLine(m_ColorString("stop [<n>]|[/all] : ", "32m") + "stop a specific file, 'n' is the index,or stop all files");
			m_WriteLine(m_ColorString("uploads : ", "32m") + "display uploads");
			m_WriteLine(m_ColorString("shared : ", "32m") + "display your shared files");
		}

		private void m_DisplayStart()
		{
			m_WriteLine("_____________________________________________");
			m_WriteLine();
			m_WriteLine("To control lphant using your browser you must enable it with: 'setconfig WebInterfaceEnabled true'");
			m_WriteLine("and open your browser at http://127.0.0.1:" + pref.TCPPort + "/ to control lphant");
			m_WriteLine("You can set the password for controling lphant with 'setpass mypassword' command");
			m_WriteLine("You can enable auto connect at start up with 'setconfig AutoReconnect True'");
			m_WriteLine("Type 'help' for more help");
			m_WriteLine("_____________________________________________");
			m_WriteLine();
		}

		public static string SizeToString(uint size)
		{
			return SizeToString((ulong)size);
		}

		public static string SizeToString(ulong size)
		{
			if (size == 0)
			{
				return "0";
			}
			StringBuilder stringBuilder = new StringBuilder();
			if (size < 1024)
			{
				stringBuilder.Append(size);
				stringBuilder.Append(" B");
			}
			else if (size >= 1024 && size < 1048576)
			{
				stringBuilder.Append(size / 1024);
				stringBuilder.Append(" KB");
			}
			else if (size >= 1048576 && size < 1073741824)
			{
				stringBuilder.Append(((float)size / 1048576f).ToString("###0.##"));
				stringBuilder.Append(" MB");
			}
			else if (size >= 1073741824)
			{
				stringBuilder.Append(((float)size / 1.0737418E+09f).ToString("###0.##"));
				stringBuilder.Append(" GB");
			}
			return stringBuilder.ToString();
		}

		private void m_SetPaging()
		{
			m_paging = true;
			m_LastPaging = DateTime.Now;
		}

		private void m_UnsetPaging()
		{
			StringEnumerator enumerator = m_LogMessage.GetEnumerator();
			try
			{
				while (enumerator.MoveNext())
				{
					string current = enumerator.Current;
					m_WriteLine(current);
					m_DisplayPrompt();
				}
			}
			finally
			{
				if (enumerator is IDisposable disposable)
				{
					disposable.Dispose();
				}
			}
			m_LogMessage.Clear();
			m_paging = false;
		}

		private void m_LockUnlock()
		{
			m_lock = !m_lock;
		}

		private bool m_MaxPagingTimeReach()
		{
			if (DateTime.Now - m_LastPaging > TimeSpan.FromSeconds((double)(int)m_MaxPagingTime))
			{
				return true;
			}
			return false;
		}

		private void m_SortSearchList(string sort, string sortOrder)
		{
			if (m_SearchList == null)
			{
				return;
			}
			try
			{
				searchSorter = new SearchListSorter();
				searchSorter.orderValue = sort;
				if (sortOrder == null || sortOrder != "asc")
				{
					searchSorter.sortOrder = -1;
				}
				else
				{
					searchSorter.sortOrder = 1;
				}
				SortedList searchList = new SortedList(m_SearchList, searchSorter);
				m_SearchList = searchList;
			}
			catch (Exception)
			{
			}
		}
	}
}
namespace eLePhant.Types
{
	public class Constants
	{
		public enum Log : byte
		{
			Version = 3,
			Verbose = 2,
			Info = 1,
			Notify = 0
		}

		public enum AllowViewShared : byte
		{
			All = 2,
			Friends = 1,
			Nobody = 0
		}

		public enum FileType : byte
		{
			Unknow,
			Avi,
			Ogm,
			Mp3,
			Zip
		}

		public enum Priority : byte
		{
			VeryLow = 4,
			Low = 0,
			Normal = 1,
			High = 2,
			VeryHigh = 3,
			Auto = 5
		}

		public enum ServerPriority : byte
		{
			Low = 2,
			High = 1,
			Normal = 0
		}

		public enum Avi : byte
		{
			Size,
			VFps,
			Length,
			Width,
			Height,
			VCodec,
			VBitrate,
			ACodec,
			AChannel,
			ABitrate,
			ASampleRate
		}

		public enum SearchResultState : byte
		{
			New,
			AlreadyDownloading,
			AlreadyDownloaded
		}

		public enum FriendLevel : byte
		{
			NoFriend,
			Friend,
			FriendSlot
		}
	}
}
namespace eLePhant.WebInterface
{
	internal class CWebServer
	{
		private Hashtable m_Sessions;

		internal Globalization WebGlobalization;

		public CWebServer()
		{
			m_Sessions = new Hashtable();
			WebGlobalization = new Globalization(CKernel.LangDirectory, "interface_", "xml", CKernel.Preferences.GetString("Language"));
		}

		public void ProcessRequest(string path, string extension, string cookie, string queryString, CWebCacheServerConnection cnn)
		{
			CleanSessions();
			if (cookie.Length == 0)
			{
				cookie = m_GenerateCookie();
				CWebServerSession value = new CWebServerSession(path, extension, cookie, queryString, cnn);
				m_Sessions.Add(cookie, value);
				return;
			}
			CWebServerSession cWebServerSession = null;
			if (m_Sessions.ContainsKey(cookie))
			{
				cWebServerSession = (CWebServerSession)m_Sessions[cookie];
			}
			else
			{
				cWebServerSession = new CWebServerSession(path, extension, cookie, queryString, cnn);
				m_Sessions.Add(cookie, cWebServerSession);
			}
			cWebServerSession.Process(path, extension, cookie, queryString, cnn);
		}

		private void CleanSessions()
		{
			ArrayList arrayList = new ArrayList();
			foreach (string key2 in m_Sessions.Keys)
			{
				CWebServerSession cWebServerSession = (CWebServerSession)m_Sessions[key2];
				if (DateTime.Now - cWebServerSession.LastReception > new TimeSpan(0, 30, 0))
				{
					arrayList.Add(key2);
				}
			}
			foreach (string item in arrayList)
			{
				m_Sessions.Remove(item);
			}
		}

		private string m_GenerateCookie()
		{
			Random random = new Random();
			byte[] array = new byte[28];
			random.NextBytes(array);
			return "lphantSessionID=" + Convert.ToBase64String(array);
		}

		public string GetTemplate(string pageName)
		{
			byte[] array;
			try
			{
				Assembly assembly = Assembly.GetAssembly(typeof(CKernel));
				assembly.GetManifestResourceNames();
				Stream manifestResourceStream = assembly.GetManifestResourceStream("eLePhant.WebInterface.Templates.Default." + pageName);
				array = new byte[manifestResourceStream.Length];
				manifestResourceStream.Read(array, 0, (int)manifestResourceStream.Length);
			}
			catch
			{
				string s = "404 NOT FOUND";
				array = Encoding.Default.GetBytes(s);
			}
			return Encoding.Default.GetString(array);
		}

		public byte[] GetFileStatusImage(string strHash)
		{
			//IL_0017: Unknown result type (might be due to invalid IL or missing references)
			//IL_001d: Expected O, but got Unknown
			InterfaceFile downloadFile = CKernel.InterfaceGateway[0].GetDownloadFile(strHash);
			if (downloadFile == null)
			{
				return null;
			}
			Bitmap val = new Bitmap(90, 15);
			Graphics val2 = Graphics.FromImage((Image)(object)val);
			val2.Clear(Color.Red);
			DrawBar(downloadFile, val2, new Rectangle(0, 0, 90, 15), PercentBar: true, PercentNumber: true);
			val2.Flush();
			MemoryStream memoryStream = new MemoryStream();
			((Image)val).Save((Stream)memoryStream, ImageFormat.Gif);
			byte[] array = new byte[memoryStream.Length];
			memoryStream.Seek(0L, SeekOrigin.Begin);
			memoryStream.Read(array, 0, (int)memoryStream.Length);
			return array;
		}

		public byte[] GetImage(string imageName)
		{
			if (imageName.Length == 32)
			{
				return GetFileStatusImage(imageName);
			}
			byte[] array;
			try
			{
				Assembly assembly = Assembly.GetAssembly(typeof(CeLePhantResources));
				string text = ".gif";
				Stream manifestResourceStream = assembly.GetManifestResourceStream("eLePhantRes.Classic." + imageName + text);
				if (manifestResourceStream == null)
				{
					text = ".bmp";
					manifestResourceStream = assembly.GetManifestResourceStream("eLePhantRes.Classic." + imageName + text);
				}
				if (manifestResourceStream == null)
				{
					text = ".ico";
					manifestResourceStream = assembly.GetManifestResourceStream("eLePhantRes.Classic." + imageName + text);
				}
				if (manifestResourceStream == null)
				{
					text = ".jpg";
					manifestResourceStream = assembly.GetManifestResourceStream("eLePhantRes.Classic." + imageName + text);
				}
				if (text != ".gif" && text != ".jpg")
				{
					Image val = Image.FromStream(manifestResourceStream);
					Stream stream = new MemoryStream();
					val.Save(stream, ImageFormat.Gif);
					array = new byte[stream.Length];
					stream.Seek(0L, SeekOrigin.Begin);
					stream.Read(array, 0, (int)stream.Length);
				}
				else
				{
					array = new byte[manifestResourceStream.Length];
					manifestResourceStream.Read(array, 0, (int)manifestResourceStream.Length);
				}
			}
			catch
			{
				array = null;
			}
			return array;
		}

		public static void DrawBar(InterfaceFile file, Graphics g, Rectangle rec, bool PercentBar, bool PercentNumber)
		{
			//IL_02a9: Unknown result type (might be due to invalid IL or missing references)
			//IL_02b0: Expected O, but got Unknown
			//IL_0311: Unknown result type (might be due to invalid IL or missing references)
			//IL_031b: Unknown result type (might be due to invalid IL or missing references)
			//IL_032b: Expected O, but got Unknown
			//IL_032b: Expected O, but got Unknown
			//IL_0245: Unknown result type (might be due to invalid IL or missing references)
			//IL_024b: Expected O, but got Unknown
			//IL_01a0: Unknown result type (might be due to invalid IL or missing references)
			//IL_01a6: Expected O, but got Unknown
			Color color = Color.Gold;
			int num = 0;
			Rectangle rectangle = new Rectangle(rec.Left, rec.Top, rec.Width, rec.Height);
			Color color2 = Color.Red;
			int num2 = rectangle.Left;
			int num3 = 0;
			for (int i = 0; i < file.ChunksStatus.Length; i++)
			{
				num3 = (int)decimal.Round((decimal)(rectangle.Right - num2 - num) / (decimal)(file.ChunksStatus.Length - i + 1), 0);
				color2 = file.ChunksStatus[i] switch
				{
					3 => (file.Status != 9) ? Color.Black : Color.Green, 
					0 => Color.Red, 
					1 => Color.Gray, 
					2 => Color.LightGray, 
					4 => Color.Yellow, 
					_ => Color.Red, 
				};
				if (file.ChunksStatus[i] == 0 && file.ChunksAvaibility != null && file.ChunksAvaibility[i] > 0)
				{
					int num4 = file.ChunksAvaibility[i] * 4;
					if (num4 > 200)
					{
						num4 = 200;
					}
					num4 = Math.Abs(200 - num4);
					color2 = Color.FromArgb(255, num4, num4, 255);
				}
				try
				{
					if (num3 <= 0)
					{
						continue;
					}
					if (color != color2)
					{
						if (color == Color.Gold)
						{
							color = color2;
							num += num3;
							continue;
						}
						Color color3 = color;
						num += num3;
						LinearGradientBrush val = new LinearGradientBrush(new Rectangle(num2, rectangle.Top, num, rectangle.Height), color, color3, 90f);
						g.FillRectangle((Brush)(object)val, num2, rectangle.Top, num, rectangle.Height);
						num2 += num;
						num = 0;
						color = color2;
					}
					else
					{
						num += num3;
					}
				}
				catch
				{
					num2 += num;
				}
			}
			if (num2 < rectangle.Right)
			{
				try
				{
					Color color3 = color;
					num += num3;
					if (num + num2 >= rectangle.Right)
					{
						num = rectangle.Right - num2 - 1;
					}
					LinearGradientBrush val = new LinearGradientBrush(new Rectangle(num2, rectangle.Top, num, rectangle.Height), color2, color3, 90f);
					g.FillRectangle((Brush)(object)val, num2, rectangle.Top, num, rectangle.Height);
				}
				catch
				{
				}
			}
			decimal percentCompleted = file.PercentCompleted;
			if (PercentBar)
			{
				int num5 = (int)(percentCompleted * (decimal)(rec.Right - rec.Left));
				Pen val2 = new Pen(Color.FromArgb(82, 246, 91), 2f);
				g.DrawLine(val2, rec.Left, rec.Top + 1, rec.Left + num5, rec.Top + 1);
			}
			if (PercentNumber)
			{
				g.DrawString((byte)(percentCompleted * 100m) + " %", new Font("Microsoft Sans Serif", 7.25f, (GraphicsUnit)3), (Brush)new SolidBrush(Color.White), (RectangleF)rectangle);
			}
		}
	}
	internal class CWebServerSession
	{
		private string m_Cookie;

		private bool m_Validated;

		private Hashtable m_Variables;

		private DateTime m_LastReception;

		private CWebCacheServerConnection m_Connection;

		public DateTime LastReception => m_LastReception;

		public CWebServerSession(string path, string extension, string cookie, string queryString, CWebCacheServerConnection cnn)
		{
			m_Cookie = "";
			m_Validated = false;
			m_Variables = new Hashtable();
			Process(path, extension, cookie, queryString, cnn);
		}

		public void Process(string path, string extension, string cookie, string queryString, CWebCacheServerConnection cnn)
		{
			m_LastReception = DateTime.Now;
			lock (this)
			{
				m_Variables.Clear();
				if (queryString.Length > 0)
				{
					Regex regex = new Regex("(?<variable>\\w+)=(?<value>[^&$]+)");
					Match match = regex.Match(queryString);
					while (match.Success)
					{
						m_Variables.Add(match.Groups["variable"].ToString(), match.Groups["value"].ToString());
						match = match.NextMatch();
					}
				}
				string text = "gifpngjpgicobmp";
				m_Connection = cnn;
				if (m_Cookie != cookie)
				{
					m_Cookie = cookie;
					m_Validated = false;
					m_ReturnLogonScreen();
				}
				else if (text.IndexOf(extension) >= 0)
				{
					if (m_Validated || path == "lphant" || path == "favicon")
					{
						m_ReturnGenericImage(path, extension);
					}
					else
					{
						m_RedirectToLogon();
					}
				}
				else if (path.IndexOf("logon") >= 0)
				{
					if (m_Validated)
					{
						m_RedirectToMain();
					}
					else
					{
						m_ProcessLogonScreen(path);
					}
				}
				else if (!m_Validated)
				{
					m_RedirectToLogon();
				}
				else
				{
					m_ReturnGenericScreen(path, extension);
				}
			}
		}

		private void m_RedirectTo(string page)
		{
			byte[] bytes = Encoding.Default.GetBytes("302 Moved");
			string text = "HTTP/1.x 302 Found\r\n";
			text = text + "Location: /WebInterface/" + page + ".asp\r\n";
			text += "Content-Type:text/html\r\n";
			text = text + "Content-Length: " + bytes.Length + "\r\n";
			text += "Age: 0\r\n";
			text += "Cache-Control: no-cache\r\n";
			object obj = text;
			text = string.Concat(obj, "Server: lphant", 2u.ToString(), ".", 8u, "\r\n");
			text += "Connection: keep-alive\r\n";
			text += "\r\n";
			byte[] bytes2 = Encoding.Default.GetBytes(text);
			MemoryStream memoryStream = new MemoryStream();
			memoryStream.Write(bytes2, 0, text.Length);
			memoryStream.Write(bytes, 0, bytes.Length);
			memoryStream.Seek(0L, SeekOrigin.Begin);
			m_Connection.SendPacket(memoryStream);
		}

		private void m_WriteNotFoundHeader(MemoryStream buffer, int length)
		{
			string text = "HTTP/1.x 404 Not Found\r\n";
			text += "Content-Type:text/html\r\n";
			text += "Age: 0\r\n";
			text = text + "Content-Length: " + length + "\r\n";
			object obj = text;
			text = string.Concat(obj, "Server: lphant", 2u.ToString(), ".", 8u, "\r\n");
			text += "Connection: keep-alive\r\n";
			text += "\r\n";
			byte[] bytes = Encoding.Default.GetBytes(text);
			buffer.Write(bytes, 0, text.Length);
		}

		private string m_XmlEscape(string orgString)
		{
			string text = orgString.Replace("&", "&amp;");
			text = text.Replace("<", "&lt;");
			text = text.Replace(">", "&gt;");
			text = text.Replace("'", "&apos;");
			return text.Replace("\"", "&quot;");
		}

		private void m_WriteHeader(MemoryStream buffer, int length, bool setCookie, string contentType, bool gzip)
		{
			string text = "HTTP/1.x 200 ok\r\n";
			text = ((contentType.Length != 0) ? (text + "Content-Type: " + contentType + "\r\n") : (text + "Content-Type: text/html\r\n"));
			if (gzip)
			{
				text += "Content-Encoding: gzip\r\n";
			}
			text = text + "Content-Length: " + length + "\r\n";
			text += "Age: 0\r\n";
			text += "Cache-Control: no-cache\r\n";
			object obj = text;
			text = string.Concat(obj, "Server: lphant", 2u.ToString(), ".", 8u, "\r\n");
			text += "Connection: keep-alive\r\n";
			if (setCookie)
			{
				text = text + "Set-Cookie: " + m_Cookie + "; path=/\r\n";
			}
			text += "\r\n";
			byte[] bytes = Encoding.Default.GetBytes(text);
			buffer.Write(bytes, 0, text.Length);
		}

		private void m_RedirectToMain()
		{
			m_RedirectTo("main");
		}

		private void m_RedirectToLogon()
		{
			m_RedirectTo("logon");
		}

		private void m_ProcessLogonScreen(string path)
		{
			if (m_Variables.Count > 0 && CKernel.InterfaceGateway[0].CheckPw((string)m_Variables["psw"]))
			{
				m_Validated = true;
				m_RedirectToMain();
			}
			else
			{
				m_ReturnLogonScreen();
			}
		}

		private void m_ReturnLogonScreen()
		{
			string s = m_BuildPage(CKernel.WebServer.GetTemplate("logon.asp"));
			byte[] bytes = Encoding.Default.GetBytes(s);
			MemoryStream memoryStream = new MemoryStream();
			m_WriteHeader(memoryStream, bytes.Length, setCookie: true, "", gzip: false);
			memoryStream.Write(bytes, 0, bytes.Length);
			memoryStream.Seek(0L, SeekOrigin.Begin);
			m_Connection.SendPacket(memoryStream);
		}

		private void m_ReturnGenericScreen(string path, string extension)
		{
			if (path == "list" && m_Variables.Count > 0)
			{
				m_ProcessFileAcctions();
			}
			if (path == "addlink" && m_Variables.Count > 0)
			{
				m_ProcessFileAcctions();
			}
			if (path == "status" && m_Variables.Count > 0)
			{
				m_ProcessGeneralActions();
			}
			if (path == "servers" && m_Variables.Count > 0)
			{
				m_ProcessServerActions();
			}
			if (path == "preferences" && m_Variables.Count > 0)
			{
				m_ProcessPreferences();
			}
			string text = m_BuildPage(CKernel.WebServer.GetTemplate(path + "." + extension));
			byte[] array;
			if (extension == "xml" || extension == "xsl")
			{
				UTF8Encoding uTF8Encoding = new UTF8Encoding();
				array = uTF8Encoding.GetBytes(text);
			}
			else
			{
				array = Encoding.Default.GetBytes(text);
			}
			bool gzip = false;
			if (array.Length > 1300)
			{
				CLog.Log(Constants.Log.Verbose, "Compressed from " + array.Length);
				Compresion compresion = new Compresion(array, CompressionType.GZip);
				array = compresion.ToArray;
				gzip = true;
				CLog.Log(Constants.Log.Verbose, "Compressed to " + array.Length);
			}
			MemoryStream memoryStream = new MemoryStream();
			if (text != "404 NOT FOUND")
			{
				m_WriteHeader(contentType: (!(extension == "xml") && !(extension == "xsl")) ? "text/html" : "application/xml", buffer: memoryStream, length: array.Length, setCookie: false, gzip: gzip);
			}
			else
			{
				m_WriteNotFoundHeader(memoryStream, array.Length);
			}
			memoryStream.Write(array, 0, array.Length);
			memoryStream.Seek(0L, SeekOrigin.Begin);
			CLog.Log(Constants.Log.Verbose, "Sent: " + path);
			m_Connection.SendPacket(memoryStream);
		}

		private void m_ReturnGenericImage(string name, string extension)
		{
			byte[] image = CKernel.WebServer.GetImage(name);
			if (image == null)
			{
				MemoryStream memoryStream = new MemoryStream();
				m_WriteNotFoundHeader(memoryStream, 0);
				memoryStream.Write(image, 0, image.Length);
				memoryStream.Seek(0L, SeekOrigin.Begin);
				m_Connection.SendPacket(memoryStream);
			}
			else
			{
				string contentType = "image/" + extension;
				MemoryStream memoryStream = new MemoryStream();
				m_WriteHeader(memoryStream, image.Length, setCookie: false, contentType, gzip: false);
				memoryStream.Write(image, 0, image.Length);
				memoryStream.Seek(0L, SeekOrigin.Begin);
				CLog.Log(Constants.Log.Verbose, "Sent: " + name);
				m_Connection.SendPacket(memoryStream);
			}
		}

		private void m_ProcessGeneralActions()
		{
			if (!m_Variables.ContainsKey("action"))
			{
				return;
			}
			string text = (string)m_Variables["action"];
			string str;
			if ((str = text) != null)
			{
				str = string.IsInterned(str);
				if ((object)str == "connect")
				{
					CKernel.InterfaceGateway[0].ConnectToaServer();
				}
			}
		}

		private void m_ProcessServerActions()
		{
			if (m_Variables.ContainsKey("addip") && m_Variables.ContainsKey("addport"))
			{
				string text = HttpUtility.UrlDecode((string)m_Variables["addip"]);
				string text2 = HttpUtility.UrlDecode((string)m_Variables["addport"]);
				if (text.Length > 0 && text2.Length > 0)
				{
					CKernel.InterfaceGateway[0].DownloadElink("ed2k://|server|" + text + "|" + text2 + "|/", stopped: false);
					return;
				}
			}
			if (m_Variables.ContainsKey("srvlist"))
			{
				string text3 = HttpUtility.UrlDecode((string)m_Variables["srvlist"]);
				if (text3.Length > 0)
				{
					CKernel.InterfaceGateway[0].DownloadServerList(text3);
					return;
				}
			}
			if (!m_Variables.ContainsKey("action") || !m_Variables.ContainsKey("srv") || !m_Variables.ContainsKey("pt"))
			{
				return;
			}
			string text4 = (string)m_Variables["action"];
			string value = (string)m_Variables["srv"];
			string value2 = (string)m_Variables["pt"];
			string str;
			if ((str = text4) == null)
			{
				return;
			}
			str = string.IsInterned(str);
			if ((object)str != "connect")
			{
				if ((object)str != "delete")
				{
					if ((object)str != "prlo")
					{
						if ((object)str != "prno")
						{
							if ((object)str == "prhi")
							{
								CKernel.InterfaceGateway[0].SetServerPriority(Convert.ToUInt32(value), Convert.ToUInt16(value2), Constants.ServerPriority.High);
							}
						}
						else
						{
							CKernel.InterfaceGateway[0].SetServerPriority(Convert.ToUInt32(value), Convert.ToUInt16(value2), Constants.ServerPriority.Normal);
						}
					}
					else
					{
						CKernel.InterfaceGateway[0].SetServerPriority(Convert.ToUInt32(value), Convert.ToUInt16(value2), Constants.ServerPriority.Low);
					}
				}
				else
				{
					CKernel.InterfaceGateway[0].DeleteServer(Convert.ToUInt32(value), Convert.ToUInt16(value2));
				}
			}
			else
			{
				CKernel.InterfaceGateway[0].ConnectToServer(Convert.ToUInt32(value), Convert.ToUInt16(value2));
			}
		}

		private void m_ProcessFileAcctions()
		{
			if (!m_Variables.ContainsKey("action") && !m_Variables.ContainsKey("elink"))
			{
				return;
			}
			string text = (string)m_Variables["action"];
			foreach (string key in m_Variables.Keys)
			{
				if (key.IndexOf("id") == 0)
				{
					string text3 = (string)m_Variables[key];
					if (text3.Length == 32)
					{
						switch (text)
						{
						case "res":
							CKernel.InterfaceGateway[0].ResumeFile(text3);
							break;
						case "stp":
							CKernel.InterfaceGateway[0].StopFile(text3);
							break;
						case "can":
							CKernel.InterfaceGateway[0].CancelFile(text3);
							break;
						case "doprhi":
							CKernel.InterfaceGateway[0].SetFileDownloadPrioriry(text3, Constants.Priority.High);
							break;
						case "doprlo":
							CKernel.InterfaceGateway[0].SetFileDownloadPrioriry(text3, Constants.Priority.Low);
							break;
						case "doprno":
							CKernel.InterfaceGateway[0].SetFileDownloadPrioriry(text3, Constants.Priority.Normal);
							break;
						}
					}
				}
				else if (key == "elink")
				{
					CKernel.InterfaceGateway[0].DownloadElink(HttpUtility.UrlDecode((string)m_Variables["elink"]), stopped: false);
				}
			}
		}

		private void m_ProcessPreferences()
		{
			InterfacePreferences config = CKernel.InterfaceGateway[0].GetConfig();
			if (!m_Variables.ContainsKey("PRF_EnableWebcache"))
			{
				config.EnableWebCache = false;
			}
			foreach (string key in m_Variables.Keys)
			{
				switch (key)
				{
				case "PRF_UserName":
					config.UserName = HttpUtility.UrlDecode((string)m_Variables[key]);
					continue;
				case "PRF_MaxDownloadRate":
					config.maxDownloadRate = (float)Convert.ToDouble(m_Variables[key]);
					continue;
				case "PRF_MaxUploadRate":
					config.maxUploadRate = (float)Convert.ToDouble(m_Variables[key]);
					continue;
				case "PRF_TCPPort":
					config.TCPPort = Convert.ToUInt16(m_Variables[key]);
					continue;
				case "PRF_UDPPort":
					config.UDPPort = Convert.ToUInt16(m_Variables[key]);
					continue;
				case "PRF_MAXCONN":
					config.maxConnexions = Convert.ToInt32(m_Variables[key]);
					continue;
				case "PRF_MAXSOURCES":
					config.maxSources = Convert.ToInt32(m_Variables[key]);
					continue;
				case "PRF_VIEWSHARED":
					if ((string)m_Variables[key] == "PRF_Nobody")
					{
						config.AllowViewShared = Constants.AllowViewShared.Nobody;
						continue;
					}
					break;
				}
				if (key == "PRF_VIEWSHARED" && (string)m_Variables[key] == "PRF_Friends")
				{
					config.AllowViewShared = Constants.AllowViewShared.Friends;
					continue;
				}
				if (key == "PRF_VIEWSHARED" && (string)m_Variables[key] == "PRF_All")
				{
					config.AllowViewShared = Constants.AllowViewShared.All;
					continue;
				}
				if (key == "PRF_EnableWebcache" && (string)m_Variables[key] == "1")
				{
					config.EnableWebCache = true;
					continue;
				}
				switch (key)
				{
				case "PRF_WebcacheName":
					config.WebCacheName = HttpUtility.UrlDecode((string)m_Variables[key]);
					break;
				case "PRF_WebcachePort":
					config.WebCachePort = Convert.ToUInt16(m_Variables[key]);
					break;
				case "PRF_RemPass":
					config.RemoteControlPassword = HttpUtility.UrlDecode((string)m_Variables[key]);
					break;
				case "PRF_SharedFolders1":
					config.sharedFolders[0] = HttpUtility.UrlDecode((string)m_Variables[key]);
					break;
				case "PRF_SharedFolders2":
				{
					string text4 = HttpUtility.UrlDecode((string)m_Variables[key]);
					string[] array3 = text4.Split(new char[1] { '\n' });
					string text5 = config.sharedFolders[0];
					config.sharedFolders = new string[array3.Length + 1];
					config.sharedFolders[0] = text5;
					int num2 = 1;
					string[] array2 = array3;
					foreach (string text6 in array2)
					{
						config.sharedFolders[num2] = text6.Replace("\r", "");
						num2++;
					}
					break;
				}
				case "PRF_TempFolders":
				{
					string text2 = HttpUtility.UrlDecode((string)m_Variables[key]);
					string[] array = text2.Split(new char[1] { '\n' });
					config.TempFolders = new string[array.Length];
					int num = 0;
					string[] array2 = array;
					foreach (string text3 in array2)
					{
						config.TempFolders[num] = text3.Replace("\r", "");
						num++;
					}
					break;
				}
				}
			}
			CKernel.InterfaceGateway[0].SetConfig(config);
		}

		private string m_BuildPreferences(string var)
		{
			string text = "";
			InterfacePreferences config = CKernel.InterfaceGateway[0].GetConfig();
			switch (var)
			{
			case "UserName":
				text = config.UserName;
				break;
			case "MaxDownloadRate":
				text = config.maxDownloadRate.ToString();
				break;
			case "MaxUploadRate":
				text = config.maxUploadRate.ToString();
				break;
			case "TCPPort":
				text = config.TCPPort.ToString();
				break;
			case "UDPPort":
				text = config.UDPPort.ToString();
				break;
			case "MAXCONN":
				text = config.maxConnexions.ToString();
				break;
			case "MAXSOURCES":
				text = config.maxSources.ToString();
				break;
			case "SharedFolders1":
				text = config.sharedFolders[0];
				break;
			case "TempFolders":
			{
				text = "";
				for (int i = 0; i < config.TempFolders.Length; i++)
				{
					text = text + config.TempFolders[i] + "\r\n";
				}
				break;
			}
			case "SharedFolders2":
				text = "";
				if (config.sharedFolders.Length > 1)
				{
					for (int j = 1; j < config.sharedFolders.Length; j++)
					{
						text = text + config.sharedFolders[j] + "\r\n";
					}
				}
				break;
			case "AllChecked":
				text = ((config.AllowViewShared != Constants.AllowViewShared.All) ? "" : "selected");
				break;
			case "FriendsChecked":
				text = ((config.AllowViewShared != Constants.AllowViewShared.Friends) ? "" : "selected");
				break;
			case "NobodyChecked":
				text = ((config.AllowViewShared != Constants.AllowViewShared.Nobody) ? "" : "selected");
				break;
			case "EnableWebcache":
				text = ((!config.EnableWebCache) ? "" : "checked");
				break;
			case "WebcacheName":
				text = config.WebCacheName;
				break;
			case "WebcachePort":
				text = config.WebCachePort.ToString();
				break;
			case "RemotePass":
				text = config.RemoteControlPassword;
				break;
			}
			return HttpUtility.HtmlEncode(text);
		}

		private string m_BuildServersList(string variable)
		{
			InterfaceServer[] serverList = CKernel.InterfaceGateway[0].GetServerList();
			string text = "";
			string text2 = "";
			InterfaceServer[] array = serverList;
			foreach (InterfaceServer interfaceServer in array)
			{
				text2 = variable;
				text2 = text2.Replace("SEVERNAME", HttpUtility.HtmlEncode(interfaceServer.Name));
				text2 = text2.Replace("ADDRESS", interfaceServer.IP + ":" + interfaceServer.Port);
				text2 = text2.Replace("FAILED", interfaceServer.FailedConnections.ToString());
				text2 = text2.Replace("ID", interfaceServer.ID.ToString());
				text2 = text2.Replace("PORT", interfaceServer.Port.ToString());
				text2 = text2.Replace("FILES", interfaceServer.Files.ToString());
				text2 = text2.Replace("USERS", interfaceServer.Users.ToString());
				text2 = text2.Replace("SELLO", (interfaceServer.Priority == Constants.ServerPriority.Low) ? "selected" : "");
				text2 = text2.Replace("SELNO", (interfaceServer.Priority == Constants.ServerPriority.Normal) ? "selected" : "");
				text2 = text2.Replace("SELHI", (interfaceServer.Priority == Constants.ServerPriority.High) ? "selected" : "");
				text += text2;
			}
			return text;
		}

		private string m_BuildUploadsList(string variable)
		{
			InterfaceClient[] uploadingSources = CKernel.InterfaceGateway[0].GetUploadingSources();
			string text = "";
			string text2 = "";
			InterfaceClient[] array = uploadingSources;
			foreach (InterfaceClient interfaceClient in array)
			{
				text2 = variable;
				text2 = text2.Replace("NAME", HttpUtility.HtmlEncode(interfaceClient.Name));
				text2 = text2.Replace("FILE", HttpUtility.HtmlEncode(interfaceClient.UpFileName));
				text2 = text2.Replace("SPEED", interfaceClient.UploadSpeed + "KB/s");
				text2 = ((interfaceClient.UploadedBytes >= 1048576) ? text2.Replace("UPLOADED", ((float)interfaceClient.UploadedBytes / 1048576f).ToString("0.00") + " MB") : text2.Replace("UPLOADED", (interfaceClient.UploadedBytes / 1024).ToString("0.00") + " KB"));
				text2 = text2.Replace("STATUS", "");
				text2 = text2.Replace("SOFTWARE", interfaceClient.Software);
				float num = 100f;
				if (interfaceClient.Software == "eDonkeyHybrid")
				{
					num = 1000f;
				}
				string newValue = ((float)interfaceClient.Version / num).ToString("0.00");
				text2 = text2.Replace("VERSION", newValue);
				text2 = text2.Replace("WEBCACHESERVER", HttpUtility.HtmlEncode(interfaceClient.WebCache));
				text += text2;
			}
			return text;
		}

		private string m_BuildPage(string template)
		{
			Regex regex = new Regex("<%=(?<variable>.[^%]+)%>", RegexOptions.IgnoreCase | RegexOptions.Multiline | RegexOptions.Compiled | RegexOptions.IgnorePatternWhitespace);
			ArrayList arrayList = new ArrayList();
			Match match = regex.Match(template);
			while (match.Success)
			{
				string text = match.Groups["variable"].ToString();
				if (!arrayList.Contains(text))
				{
					arrayList.Add(text);
				}
				match = match.NextMatch();
			}
			foreach (string item in arrayList)
			{
				string text3 = "";
				if (item == "Cookie")
				{
					text3 = m_Cookie;
				}
				else if (item == "lphantVersion")
				{
					text3 = CKernel.InterfaceGateway[0].Version;
				}
				else if (item.Substring(0, 4) == "LBL_")
				{
					text3 = HttpUtility.HtmlEncode(CKernel.WebServer.WebGlobalization[item]);
				}
				else
				{
					switch (item)
					{
					case "sortField":
						text3 = ((!m_Variables.ContainsKey("sort")) ? "transferred" : ((string)m_Variables["sort"]));
						break;
					case "sortType":
						text3 = ((!m_Variables.ContainsKey("type")) ? "number" : ((string)m_Variables["type"]));
						break;
					case "sortOrder":
						text3 = ((!m_Variables.ContainsKey("order")) ? "descending" : ((string)m_Variables["order"]));
						break;
					case "NotSortOrder":
					{
						string text5 = ((!m_Variables.ContainsKey("order")) ? "descending" : ((string)m_Variables["order"]));
						text3 = ((!(text5 == "descending")) ? "descending" : "ascending");
						break;
					}
					case "speedup":
					{
						GlobalStatus globalStatus5 = CKernel.InterfaceGateway[0].GetGlobalStatus();
						text3 = globalStatus5.UploadSpeed.ToString();
						break;
					}
					case "speeddown":
					{
						GlobalStatus globalStatus4 = CKernel.InterfaceGateway[0].GetGlobalStatus();
						text3 = globalStatus4.DowloadSpeed.ToString();
						break;
					}
					case "speedavgdown":
					{
						GlobalStatus globalStatus6 = CKernel.InterfaceGateway[0].GetGlobalStatus();
						text3 = globalStatus6.AvgDownSpeed.ToString();
						break;
					}
					case "serverstatus":
					{
						GlobalStatus globalStatus2 = CKernel.InterfaceGateway[0].GetGlobalStatus();
						text3 = HttpUtility.HtmlEncode(globalStatus2.ServerName);
						break;
					}
					case "myid":
					{
						GlobalStatus globalStatus = CKernel.InterfaceGateway[0].GetGlobalStatus();
						text3 = globalStatus.UserID.ToString();
						break;
					}
					case "serverfiles":
					{
						GlobalStatus globalStatus3 = CKernel.InterfaceGateway[0].GetGlobalStatus();
						text3 = globalStatus3.ServerFiles.ToString();
						break;
					}
					case "serverusers":
					{
						GlobalStatus globalStatus7 = CKernel.InterfaceGateway[0].GetGlobalStatus();
						text3 = globalStatus7.ServerUsers.ToString();
						break;
					}
					case "lastLogMessage":
						text3 = HttpUtility.HtmlEncode(CKernel.LastLogMessage);
						break;
					default:
						if (item.Length > 7 && item.Substring(0, 7) == "<!--srv")
						{
							text3 = m_BuildServersList(item);
						}
						else if (item.Length > 7 && item.Substring(0, 7) == "<!--upl")
						{
							text3 = m_BuildUploadsList(item);
						}
						else if (item.Length > 5 && item.Substring(0, 5) == "<file")
						{
							InterfaceFile[] downloadFileList = CKernel.InterfaceGateway[0].GetDownloadFileList();
							string text4 = item;
							foreach (InterfaceFile interfaceFile in downloadFileList)
							{
								if (interfaceFile == null)
								{
									break;
								}
								text4 = item.Replace("FILENAME", m_XmlEscape(interfaceFile.Name));
								text4 = text4.Replace("FILEHASH", interfaceFile.strHash);
								text4 = text4.Replace("FILESIZE", interfaceFile.Size.ToString());
								text4 = text4.Replace("TRANSFERRED", interfaceFile.BytesDownloaded.ToString());
								text4 = text4.Replace("USEFULLSOURCES", interfaceFile.nValidSources.ToString());
								text4 = text4.Replace("SOURCES", interfaceFile.nSources.ToString());
								text4 = text4.Replace("SPEED", interfaceFile.DownSpeed.ToString());
								text4 = text4.Replace("CATEGORY", interfaceFile.Category);
								text4 = text4.Replace("STATE", interfaceFile.Status.ToString());
								text4 = text4.Replace("PROGRESS", ((interfaceFile.Size - interfaceFile.RemainingBytes) * 100 / interfaceFile.Size).ToString());
								text4 = text4.Replace("DOWNLOADING", interfaceFile.nTransferringSources.ToString());
								text4 = text4.Replace("REMAINING", interfaceFile.RemainingBytes.ToString());
								string newValue = "";
								switch (interfaceFile.DownloadPriority)
								{
								case Constants.Priority.High:
									newValue = CKernel.WebServer.WebGlobalization["LBL_HIGH"];
									break;
								case Constants.Priority.Normal:
									newValue = CKernel.WebServer.WebGlobalization["LBL_NORMAL"];
									break;
								case Constants.Priority.Low:
									newValue = CKernel.WebServer.WebGlobalization["LBL_LOW"];
									break;
								}
								text4 = text4.Replace("PRIORITY", newValue);
								string newValue2 = "?";
								if (interfaceFile.DownSpeed > 0.3f)
								{
									TimeSpan timeSpan = TimeSpan.FromSeconds((float)(interfaceFile.RemainingBytes / 1024) / interfaceFile.DownSpeed);
									if (timeSpan.Days <= 99)
									{
										newValue2 = ((timeSpan.Days <= 0) ? "" : (timeSpan.Days + "d "));
										object obj = newValue2;
										newValue2 = string.Concat(obj, timeSpan.Hours, "h ", timeSpan.Minutes, "m");
									}
								}
								text4 = text4.Replace("ESTIMATED", newValue2);
								text3 = text3 + text4 + "\r\n";
							}
						}
						else
						{
							text3 = m_BuildPreferences(item);
						}
						break;
					}
				}
				template = template.Replace("<%=" + item + "%>", text3);
			}
			return template;
		}
	}
}
